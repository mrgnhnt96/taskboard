#!/bin/bash
# Run packaging/linux/install-check.sh in a clean container of another Linux, with systemd running and
# a person signed in.
#
#   packaging/linux/check-in-container.sh <image> <Taskboard file> <version> [install-check.sh's options]
#   SHOTS=<folder> …   # keep pictures of the window
#
# e.g. packaging/linux/check-in-container.sh fedora:latest Taskboard-1.2.0-linux-x86_64.AppImage 1.2.0
set -euo pipefail
usage="usage: check-in-container.sh <image> <file> <version> [options]"
IMAGE=${1:?$usage} FILE=$(realpath "${2:?$usage}") VERSION=${3:?$usage}
shift 3
HERE="$(cd "$(dirname "$0")" && pwd)"
tag="taskboard-check-$(echo "$IMAGE" | tr -c 'a-z0-9\n' -)"

docker build -q -t "$tag" -f - "$HERE" <<EOF
FROM $IMAGE
COPY check-deps.sh /check-deps.sh
RUN if command -v apt-get; then apt-get update -q && apt-get install -y -q systemd-sysv sudo; else dnf install -y -q systemd sudo; fi
RUN /check-deps.sh
# Fedora's is closed even to root, and Ubuntu's AppArmor, when that's the machine under this one, then
# keeps signing in from reading it.
RUN chmod u+r /etc/shadow
RUN useradd -m -s /bin/bash person && echo 'person ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/person
CMD ["/sbin/init"]
EOF

box=$(docker create --privileged --shm-size 1g "$tag")
trap 'docker rm -f "$box" >/dev/null' EXIT
docker start "$box" >/dev/null
docker exec "$box" mkdir -p /check
for f in "$HERE/install-check.sh" "$HERE/stub-claude-api.py" "$FILE" "$FILE.json"; do
  if [ -e "$f" ]; then docker cp -q "$f" "$box:/check/"; fi
done
options=()
while [ $# -gt 0 ]; do # each option names a file or folder
  docker cp -q "$(realpath "$2")" "$box:/check/"
  options+=("$1" "/check/$(basename "$2")")
  shift 2
done
docker exec "$box" chown -R person /check
# Exits with how the system is doing, which a container's is never quite.
docker exec "$box" systemctl is-system-running --wait || true
docker exec "$box" loginctl enable-linger person

code=0
docker exec -u person -w /home/person -e CI=1 -e HOME=/home/person -e SHOTS=/check/shots -e REHEARSAL="${REHEARSAL:-}" "$box" \
  /check/install-check.sh "/check/${FILE##*/}" "$VERSION" "${options[@]}" || code=$?
if [ -n "${SHOTS:-}" ]; then
  mkdir -p "$SHOTS"
  docker cp -q "$box:/check/shots/." "$SHOTS" || true
fi
exit $code

import 'dart:math';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';

/// The signature the Secure Enclave makes, for the stand-in Mac to check and its phone to sign with. Dart has none of
/// its own. It isn't made to keep a secret: a real phone's keys never get to Dart.
abstract final class P256 {
  static final _p = BigInt.parse('ffffffff00000001000000000000000000000000ffffffffffffffffffffffff', radix: 16);
  static final _n = BigInt.parse('ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551', radix: 16);
  static final _b = BigInt.parse('5ac635d8aa3a93e7b3ebbd55769886bc651d06b0cc53b0f63bce3c3e27d2604b', radix: 16);
  static final _g = _Point(
    BigInt.parse('6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296', radix: 16),
    BigInt.parse('4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5', radix: 16),
    BigInt.one,
  );
  static final _random = Random.secure();

  /// The 64 bytes `r || s`.
  static Uint8List sign(Uint8List private, List<int> data) {
    final (key, hash) = (_number(private), _number(sha256.convert(data).bytes));
    while (true) {
      final once = _number([for (var i = 0; i < 32; i++) _random.nextInt(256)]);
      if (once == BigInt.zero || once >= _n) continue;
      final r = _times(_g, once).x % _n;
      final s = once.modInverse(_n) * (hash + r * key) % _n;
      if (r != BigInt.zero && s != BigInt.zero) return Uint8List.fromList([..._bytes(r), ..._bytes(s)]);
    }
  }

  /// `public` is the uncompressed point.
  static bool holds(Uint8List public, List<int> data, Uint8List signature) {
    if (public.length != 65 || public.first != 4 || signature.length != 64) return false;
    final key = _Point(_number(public.sublist(1, 33)), _number(public.sublist(33)), BigInt.one);
    if (key.x >= _p || key.y >= _p) return false;
    if ((key.y * key.y - key.x * key.x * key.x + BigInt.from(3) * key.x - _b) % _p != BigInt.zero) return false;
    final (r, s) = (_number(signature.sublist(0, 32)), _number(signature.sublist(32)));
    if (r == BigInt.zero || s == BigInt.zero || r >= _n || s >= _n) return false;
    final (hash, inverse) = (_number(sha256.convert(data).bytes), s.modInverse(_n));
    final sum = _add(_multiply(_g, hash * inverse % _n), _multiply(key, r * inverse % _n));
    return !sum.isNothing && _plain(sum).x % _n == r;
  }

  static BigInt _number(List<int> bytes) => bytes.fold(BigInt.zero, (all, byte) => all << 8 | BigInt.from(byte));

  static List<int> _bytes(BigInt number) => [
    for (var i = 31; i >= 0; i--) ((number >> (8 * i)) & BigInt.from(255)).toInt(),
  ];

  static _Point _times(_Point point, BigInt times) => _plain(_multiply(point, times));

  static _Point _multiply(_Point point, BigInt times) {
    var sum = _Point.nothing;
    for (var bit = times.bitLength - 1; bit >= 0; bit--) {
      sum = _double(sum);
      if ((times >> bit).isOdd) sum = _add(sum, point);
    }
    return sum;
  }

  static _Point _plain(_Point point) {
    final inverse = point.z.modInverse(_p);
    final square = inverse * inverse % _p;
    return _Point(point.x * square % _p, point.y * square * inverse % _p, BigInt.one);
  }

  static _Point _double(_Point point) {
    if (point.isNothing) return point;
    final (:x, :y, :z) = point.parts;
    final (zz, yy) = (z * z % _p, y * y % _p);
    final (s, m) = (BigInt.from(4) * x * yy % _p, BigInt.from(3) * (x - zz) * (x + zz) % _p);
    final newX = (m * m - s * BigInt.two) % _p;
    return _Point(newX, (m * (s - newX) - BigInt.from(8) * yy * yy) % _p, BigInt.two * y * z % _p);
  }

  static _Point _add(_Point one, _Point other) {
    if (one.isNothing) return other;
    if (other.isNothing) return one;
    final (zz1, zz2) = (one.z * one.z % _p, other.z * other.z % _p);
    final (u1, u2) = (one.x * zz2 % _p, other.x * zz1 % _p);
    final (s1, s2) = (one.y * zz2 * other.z % _p, other.y * zz1 * one.z % _p);
    if (u1 == u2) return s1 == s2 ? _double(one) : _Point.nothing;
    final (h, r) = ((u2 - u1) % _p, (s2 - s1) % _p);
    final hh = h * h % _p;
    final (hhh, v) = (h * hh % _p, u1 * hh % _p);
    final x = (r * r - hhh - BigInt.two * v) % _p;
    return _Point(x, (r * (v - x) - s1 * hhh) % _p, h * one.z * other.z % _p);
  }
}

/// In Jacobian coordinates.
class _Point {
  const _Point(this.x, this.y, this.z);

  static final nothing = _Point(BigInt.one, BigInt.one, BigInt.zero);

  final BigInt x;
  final BigInt y;
  final BigInt z;

  bool get isNothing => z == BigInt.zero;
  ({BigInt x, BigInt y, BigInt z}) get parts => (x: x, y: y, z: z);
}

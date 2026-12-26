# A stand-in for the Claude API, so release-check.ps1 can run the real Claude Code with no account.
#   pwsh -File packaging/windows/stub-claude-api.ps1 -Port 8765
#
# Every conversation goes the same way: one shell command ($Command), then the answer $Reply. Requests
# that carry tools (Claude Code's own turns, not its small side requests) wait $Think seconds first,
# so the turn is there to be seen. It only listens on localhost and ends with its process.
param(
    [int]$Port = 8765,
    [int]$Think = 5,
    # No quotes: the board's hook wraps the command in { }, and Claude Code asks about a quote in there.
    [string]$Command = 'git commit --allow-empty -m stub-says-40217',
    [string]$Reply = 'The stub says 40217.'
)
$ErrorActionPreference = 'Stop'

$listener = [Net.HttpListener]::new()
$listener.Prefixes.Add("http://localhost:$Port/")
$listener.Start()
Write-Host "listening on http://localhost:$Port"

function Send($context, [int]$status, [string]$type, [string]$body) {
    $bytes = [Text.Encoding]::UTF8.GetBytes($body)
    $context.Response.StatusCode = $status
    $context.Response.ContentType = $type
    $context.Response.ContentLength64 = $bytes.Length
    if ($context.Request.HttpMethod -ne 'HEAD') { $context.Response.OutputStream.Write($bytes, 0, $bytes.Length) }
    $context.Response.Close()
}
function Event([string]$name, $data) {
    "event: $name`ndata: $(ConvertTo-Json $data -Depth 8 -Compress)`n`n"
}

while ($true) {
    $context = $listener.GetContext()
    try {
        $path = $context.Request.Url.AbsolutePath
        $body = [IO.StreamReader]::new($context.Request.InputStream, [Text.Encoding]::UTF8).ReadToEnd()
        Write-Host "$($context.Request.HttpMethod) $path ($($body.Length))"
        if ($path -eq '/v1/messages/count_tokens') { Send $context 200 'application/json' '{"input_tokens":10}'; continue }
        if ($path -ne '/v1/messages') {
            Send $context 404 'application/json' '{"type":"error","error":{"type":"not_found_error","message":"not in the stub"}}'
            continue
        }
        $model = if ($body -match '"model"\s*:\s*"([^"]+)"') { $Matches[1] } else { 'claude' }
        # Quotes inside a prompt are escaped, so these only match the request's own fields.
        $turn = $body -match '"tools"\s*:\s*\[\s*\{'
        $shell = @('Bash', 'PowerShell') | Where-Object { $body -match "`"name`"\s*:\s*`"$_`"" } | Select-Object -First 1
        $ran = $body -match '"type"\s*:\s*"tool_result"'
        if ($turn) { Start-Sleep $Think }
        if ($turn -and $shell -and -not $ran) {
            Write-Host "  asks for $shell"
            $stop = 'tool_use'
            $arguments = @{ command = $Command; description = 'Commit what the stub says' }
            $block = @{ type = 'tool_use'; id = "toolu_$([guid]::NewGuid().ToString('N'))"; name = $shell; input = $arguments }
            $start = @{ type = 'tool_use'; id = $block.id; name = $shell; input = @{} }
            $delta = @{ type = 'input_json_delta'; partial_json = (ConvertTo-Json $arguments -Compress) }
        } else {
            $stop = 'end_turn'
            $block = @{ type = 'text'; text = $Reply }
            $start = @{ type = 'text'; text = '' }
            $delta = @{ type = 'text_delta'; text = $Reply }
        }
        $message = @{ id = "msg_$([guid]::NewGuid().ToString('N'))"; type = 'message'; role = 'assistant'; model = $model
            content = @($block); stop_reason = $stop; stop_sequence = $null; usage = @{ input_tokens = 10; output_tokens = 10 } }
        if ($body -notmatch '"stream"\s*:\s*true') {
            Send $context 200 'application/json' (ConvertTo-Json $message -Depth 8 -Compress)
            continue
        }
        $message.content = @(); $message.stop_reason = $null
        Send $context 200 'text/event-stream' (-join @(
            Event 'message_start' @{ type = 'message_start'; message = $message }
            Event 'content_block_start' @{ type = 'content_block_start'; index = 0; content_block = $start }
            Event 'content_block_delta' @{ type = 'content_block_delta'; index = 0; delta = $delta }
            Event 'content_block_stop' @{ type = 'content_block_stop'; index = 0 }
            Event 'message_delta' @{ type = 'message_delta'; delta = @{ stop_reason = $stop; stop_sequence = $null }; usage = @{ output_tokens = 10 } }
            Event 'message_stop' @{ type = 'message_stop' }))
    } catch {
        # Claude Code hung up on a request; the next one is what matters.
        Write-Host "  $_"
    }
}

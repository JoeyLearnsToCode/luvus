# CodeBuddy Code Windows hook. Git Bash would drop backslashes from a raw path,
# so install registers this script through an encoded PowerShell command.
if ($env:LUVUS_ENV -ne "1" -or -not $env:LUVUS_SOCKET_PATH) { exit 0 }
$luvus = $env:LUVUS_BIN_PATH
if (-not $luvus -or -not (Test-Path -LiteralPath $luvus -PathType Leaf)) { $luvus = "luvus" }
try { & $luvus integration hook codebuddy *> $null } catch {}
exit 0

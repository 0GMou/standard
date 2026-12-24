Invoke-WebRequest "http://${env:VAR_SERVER_IP}:${env:VAR_PORT}" -UseBasicParsing | Out-Null

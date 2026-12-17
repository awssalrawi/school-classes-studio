#!/bin/sh
set -eu
cd "$(dirname "$0")"

# Build without exporting local server credentials to frontend tools.
pnpm build
# The server reads .env.local before starting its runtime.
exec cargo run --locked -p school-server

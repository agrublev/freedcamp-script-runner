#!/bin/bash
# Run with: devcontainer features test -f fsr -i mcr.microsoft.com/devcontainers/base:ubuntu .
set -e
source dev-container-features-test-lib

check "fsr is on PATH" command -v fsr
check "fsr prints a version" fsr --version

reportResults

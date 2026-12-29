#!/bin/bash
# Makes Radiolet.xcodeproj. A ready XcodeGen: Homebrew builds it from source on an Intel Mac, which takes eight minutes.
set -euo pipefail
version=2.49.1
sha256=85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b
cd "$(dirname "$0")"
place=$(mktemp -d)
curl -fsSL --retry 5 --retry-all-errors -o "$place/xcodegen.zip" \
    "https://github.com/yonaskolb/XcodeGen/releases/download/$version/xcodegen.zip"
echo "$sha256  $place/xcodegen.zip" | shasum -a 256 -c
unzip -q "$place/xcodegen.zip" -d "$place"
"$place/xcodegen/bin/xcodegen" generate

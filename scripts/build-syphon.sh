#!/usr/bin/env bash
# Builds vendor/Syphon.framework from the vendor/syphon-src submodule.
# See README.md "Setup" for when this is needed.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

cd "$repo_root/vendor/syphon-src"
xcodebuild -project Syphon.xcodeproj \
  -scheme Syphon \
  -configuration Release \
  -derivedDataPath build \
  ONLY_ACTIVE_ARCH=NO \
  BUILD_LIBRARY_FOR_DISTRIBUTION=YES

cp -R build/Build/Products/Release/Syphon.framework "$repo_root/vendor/Syphon.framework"

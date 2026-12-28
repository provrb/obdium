# Builds the Android APK. Needs the Android SDK and NDK, a JDK and Tauri CLI:
#   npm install -g @tauri-apps/cli@2
#   rustup target add aarch64-linux-android
# The APK is for testing: it is signed with the Android debug key.

$ErrorActionPreference = "Stop"

if (-not $env:ANDROID_HOME) { $env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk" }
if (-not $env:NDK_HOME) {
    $ndk = Get-ChildItem "$env:ANDROID_HOME\ndk" | Sort-Object { [version]$_.Name } | Select-Object -Last 1
    $env:NDK_HOME = $ndk.FullName
}
# Keep the Gradle cache on this drive; it takes several GB.
if (-not $env:GRADLE_USER_HOME) { $env:GRADLE_USER_HOME = Join-Path (Split-Path -Qualifier $PSScriptRoot) "\.gradle" }
# Without debug symbols the build needs far less disk space.
$env:CARGO_PROFILE_DEV_DEBUG = "0"
$env:CARGO_PROFILE_DEV_STRIP = "symbols"

Set-Location $PSScriptRoot
tauri android build --debug --apk --target aarch64
exit $LASTEXITCODE

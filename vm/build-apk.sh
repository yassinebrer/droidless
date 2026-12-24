#!/usr/bin/env bash
# Build a standard installable APK and a separate runtime launcher.
set -euo pipefail
tools=$(dirname "$(find "$ANDROID_HOME/build-tools" -name d8 | sort -V | tail -1)")
sdk=$(find "$ANDROID_HOME/platforms" -name android.jar | sort -V | tail -1)
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
mkdir -p images "$out"/{launcher,app,res}
"$tools/aapt2" compile --dir apk/res -o "$out/res"
"$tools/aapt2" link -I "$sdk" --manifest apk/AndroidManifest.xml --java "$out" -o "$out/app.apk" "$out"/res/*.flat
javac --release 8 -cp "$sdk" -d "$out/app" "$out/dev/droidless/splitter/R.java" apk/SplitActivity.java
"$tools/d8" --min-api 25 --lib "$sdk" --output "$out/app" "$out"/app/dev/droidless/splitter/*.class
(cd "$out/app" && zip -q ../app.apk classes.dex)
"$tools/zipalign" -f 4 "$out/app.apk" "$out/aligned.apk"
keytool -genkeypair -keystore "$out/test.p12" -alias test -storepass android -keypass android -dname "CN=Droidless CI" -keyalg RSA -validity 365 -noprompt
"$tools/apksigner" sign --ks "$out/test.p12" --ks-pass pass:android --out images/splitter.apk "$out/aligned.apk"
"$tools/apksigner" verify --verbose images/splitter.apk
"$tools/aapt2" dump badging images/splitter.apk | grep 'launchable-activity'
javac --release 8 -cp "$sdk" -d "$out/launcher" guest/Launch.java
"$tools/d8" --min-api 25 --lib "$sdk" --output "$out/launcher" "$out"/launcher/*.class
cp "$out/launcher/classes.dex" images/launch.dex

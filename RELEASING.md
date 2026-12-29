# Making a release

1. In `android/app/build.gradle.kts`, raise `versionCode` by one and set `versionName`.
2. Add the release to the top of `CHANGELOG.md`.
3. If Rust code changed, run `sh tools/android_engine.sh`. Run the tests: `cargo test --release -p lafz-core`.
4. `cd android && ./gradlew bundleRelease`. The bundle for Google Play is `app/build/outputs/bundle/release/app-release.aab`.
5. Commit, tag and push: `git tag v0.0.0 && git push origin main v0.0.0`.
6. In Play Console, make a release on the track, upload the bundle, and paste the new part of the changelog.
7. Change the version and "What's new" on the website, and make a GitHub release for the tag.

If what the app does with data or with the accessibility service changes, also update `PRIVACY.md`, the website's privacy page, and the declarations in Play Console.

## The upload key

Google Play takes a bundle only if it is signed with Lafz's upload key. Its place and password are in `android/upload.properties`, which is never in git:

```
file=C:/path/to/lafz-upload.jks
alias=lafz
password=...
```

Without that file, a release build is signed with the computer's debug key, which is enough to install it by hand. Keep a copy of the key and the password somewhere safe. Google can replace a lost upload key, but it takes days.

The store page's text and pictures are in `store/`.

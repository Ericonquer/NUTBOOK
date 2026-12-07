# Release Process

[Back to README](../../README.md) · [中文版](./releasing-cn.md)

Before opening a PR or pushing a release tag, switch to Node 22 (`nvm use` after
installing the version declared in `.nvmrc`) and run this once per clone:

```bash
npm run setup-hooks
```

The installed pre-push hook rejects tracked changes and checks the exact outgoing
range for whitespace errors. With Node 22, `npm run check:push` uses installed
dependencies to build and check frontend changes, and checks i18n when locale
files change. Run `npm run check:ci` explicitly for the full local quality suite.

PR CI detects the change scope. Documentation edits check the diff, isolated
frontend components run the frontend build and their browser tests, and shared
entry points, native code, dependencies, packaging, CI changes, and unclassified
diffs run the full cross-platform suite. `Cross-platform Gate` reports the outcome
in every case. A manual run of **CI** runs the full suite.

Release builds are intentionally manual so creating a tag does not silently spend
packaging minutes. After the PR is merged, run **Release preflight** from the
intended `main` revision. It performs the native Windows `beforeBuild` CLI-resource
check and a native macOS release compile. Only then create an immutable `vX.Y.Z`
tag pointing at that exact commit and manually run **Build desktop app** with the
tag. The build rejects tags without that exact successful preflight, uses cached
dependencies and compile intermediates, clears cached installers before packaging,
and uploads through one final release-writer job. Protect `v*` tags from force
updates in repository settings.

## macOS signed updates

Set the repository Actions variable `NUTBOOK_UPDATE_PUBLIC_KEY` to the complete `.pub` value from Tauri's signer. Store the matching private key in the Actions secret `NUTBOOK_UPDATE_PRIVATE_KEY` and its password in `NUTBOOK_UPDATE_PRIVATE_KEY_PASSWORD`. Keep an encrypted offline backup of the key and password. Keep the same signing key across releases so installed versions can verify future updates. The macOS compile step embeds the public key. Only its bundle step receives the private key.

The two `.app.tar.gz` archives and their `.sig` sidecars accompany the three installers and their SHA-256 sidecars. The build verifies all ten assets, uploads them to the draft, downloads them again, verifies both architectures and signatures, and compares the bytes. The separate manual publish workflow downloads and verifies the draft assets again. [Tauri updater signing](https://v2.tauri.app/plugin/updater/#signing)

Install the first version with the embedded key from its DMG. From then on, **Preferences → Check for updates** can offer **Restart and update** after download and verification. Updates replace the app in its existing folder. Use the DMG for first installs and when the installed app folder cannot be updated. The macOS app bundle continues to use ad-hoc signing.

## Required Release Notes Format

Use `NUTBOOK X.Y.Z — English Feature / 中文功能` as the GitHub Release title. Name the main feature or change in English first and Chinese second. Use an em dash after the version and a spaced slash between the two languages. For example, `NUTBOOK 1.5.2 — HTML Export Center / HTML 导出中心`.

Production bundles contain the pinned Playwright driver (about 13 MB uncompressed), descriptor, discovery/setup scripts and workers, with no Node or browser binaries. Reuse system Node.js 22 / 24 and validated browsers; only explicit setup installs missing Chromium into the default shared cache. Test browser preparation stays separate from packaging. Verify final resources contain the publishing-runtime driver/scripts, no wechat-runtime, Node or browser tree, and report measured installer growth.

Follow the bilingual navigation used in 1.3.0. Automatically generated change lists are input, not the final release body.

1. Start with `# NUTBOOK X.Y.Z`, followed by `[中文](#user-content-zh) | [English](#user-content-en)`.
2. Put Chinese first: a standalone `<a id="zh"></a>`, `## 中文`, `### 新增功能`, and `### 安装说明`.
3. Separate languages with `---`; use `<a id="en"></a>`, `## English`, `### What's new`, and `### Installation` for English.
4. Each language includes feature changes, all three installer names, SHA-256 and first-launch guidance, and the previous-to-current comparison link.
5. Preserve the historical `user-content-` navigation prefix. Before publishing, read back the remote draft and check the Release title (the `name` field from `gh release view <tag> --json name`), navigation and anchors, section order, version, asset names, and links.
6. Do not highlight the license when it has not changed, and never replace the existing declaration from a template. Keep the release as a draft until formatting and installer checks are complete; uploading assets is not publication.

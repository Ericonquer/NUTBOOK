# User Guide

[Back to README](../../README.md) · [中文版](./user-guide-cn.md)

### 1. Download and Install

1. Open [GitHub Releases](https://github.com/Ericonquer/NUTBOOK/releases/latest) and select the latest version.
2. Choose the build for your Mac: Apple Silicon for M1 / M2 / M3 / M4 and later chips, or Intel for an Intel Mac.
3. Download the DMG, open it, and drag `NUTBOOK` into `Applications`.

On Windows, download the `x64-setup.exe` installer and follow its installation prompts.

### Optional publishing tools

The main installer includes no Node.js or browser, only the pinned Playwright driver and publishing scripts (about 13 MB uncompressed). **You can copy drafts into a platform without setup** using the title and body copy controls in the preview. Only automatic delivery needs these tools; thumbnail and PDF/PNG screenshot engines keep their existing setup paths.

1. Open Markdown → **Format** → **Send to WeChat / Weibo / X drafts**. NUTBOOK checks system Node.js 22 or 24, then reads the executable and version of existing Chrome / Edge / Chromium without launching a browser, visiting a platform, signing in, or downloading. Available tools show sending controls directly. Results are shared for this session across platforms; X additionally requires Google Chrome. Check again forces a refresh, and the actual delivery checks browser connectivity.
2. Missing tools show as ready, missing, or failed verification. Browser checks wait until Node is available. **Copy setup for agent** includes the actual checks, missing items, and size estimates. Existing programs are reused; downloads require your confirmation.
3. For manual setup, select **Install manually**. Both methods share one bounded scroll area. Install system [Node.js](https://nodejs.org/en/download) 22 or 24 if needed, then run the copied command in macOS Terminal or Windows PowerShell. The script reuses Node instead of downloading a second copy.
4. Only when no browser is found does the explicitly executed command download Chromium through the bundled Playwright into its default shared cache. An existing browser that fails validation needs an update or diagnosis first; setup does not install a duplicate. X requires system Google Chrome; setup asks you to install Chrome instead of replacing it or substituting Chromium.
5. Return and select **Check again**. Successful validation hides setup and enables sending. Installation itself never signs in or sends drafts.

Estimates depend on missing items: system Node needs about 30–60 MB download and 80–150 MB disk; Chromium alone about 150–250 MB download and 400–600 MB disk, plus temporary extraction space. Actual sizes depend on the installer. Existing compatible Node and browser require no additional download. Default shared Chromium caches are `~/Library/Caches/ms-playwright` on macOS, `%LOCALAPPDATA%/ms-playwright` on Windows, and `~/.cache/ms-playwright` on Linux. Setup does not change global PATH, the default browser or daily browser profiles. NUTBOOK login data remains separate in its app data directory. Previously downloaded NUTBOOK tools can be reused as fallback candidates and are not deleted automatically.

On macOS, delivery launches a separate browser instance through the system application service while keeping login profiles separate from daily browsing. Only login and explicit View actions open visible windows; NUTBOOK does not require permission to modify other apps.

Closing the panel retains your draft. Retry the command after a network failure; existing programs and login data are not replaced. If a browser update breaks validation, update or diagnose it and check again. After moving or reinstalling NUTBOOK, copy a fresh command from the current app.


### 2. Complete the First macOS Authorization

Current GitHub builds use a complete ad-hoc signature because the project does not yet use a paid Apple Developer ID. On first launch, macOS may say it cannot verify the developer:

1. Open System Settings.
2. Go to Privacy & Security.
3. Find the blocked NUTBOOK notice near the bottom.
4. Choose Open Anyway / Allow.

If macOS reports that NUTBOOK is “damaged” and provides no approval option, report the exact package name instead of removing its quarantine attribute.

### 3. Open Artifact Access from an Empty Library

The first launch opens the empty **All Files** tab. Click **Artifact Access** in the center of the page to open **Settings → Artifact Access**.

Switch between **Project Artifact Access** and **Skill Artifact Access** to discover, review, and import existing artifacts. Agent setup, repair, and task connections are in **Settings → Agent**.

### 4. Enable an Agent Integration

Select an Agent on the left of **Agent**, then click the chain icon beside **Artifact Access** to enable its integration. The wrench repairs that Agent's unhealthy integration. Click the chain again to confirm disabling it; existing artifacts are preserved.

**Task execution** is independent. Currently supports installed Codex and WorkBuddy on macOS. Codex reuses its desktop login; WorkBuddy requires an initial sign-in on its official website. Choose an Agent on the first assignment and review its result in NUTBOOK. Revisions continue with the last successful Agent in one click, reusing that issue’s session. The adjacent Reassign task button changes the Agent and is hidden while running. This first version returns Markdown without image generation or web research. The chain connects or disconnects; the refresh icon reconnects. Disconnecting preserves login details and results. Cancel an active task first.

NUTBOOK changes only the selected, reliably detected integration. It does not modify `PATH`, deploy through symlinks, overwrite files whose ownership cannot be proven, or silently downgrade a newer version.

### 5. Add an Artifact with One Sentence

Return to an integrated Agent and say:

> Add this artifact to NUTBOOK.

The Agent can use nbskill to register artifact identity and editing capabilities, then use the Nutbook CLI when you explicitly ask it to connect the artifact. You do not need to find hidden folders, copy long paths, or understand manifests.

Artifacts with the complete NUTBOOK HTML editing protocol receive native light-editing capabilities. Ordinary HTML without the protocol can still be edited safely through a same-directory editable copy.

### You Can Also Use NUTBOOK Without Agent Integrations

* Discover existing Agent project and task artifacts in **Project Artifact Access**, then confirm them manually.

* Add a local folder directly.

* Add one Markdown / HTML file directly.

* Manage output folders from content-generating Skills under **Skill Artifact Access**.

### Thumbnail Engine

When a usable thumbnail engine is available, NUTBOOK uses it to generate HTML / Markdown thumbnails. Otherwise the app displays placeholders and lets you detect available engines, explicitly enable system Chrome as a fallback, or follow the installation guidance for a screenshot engine. NUTBOOK does not invoke Chrome silently.

## File Version History

Use **More → Version history** to view saved versions of the current Markdown / HTML file. **Settings → Version history** lists history across files, with storage limits, cleanup actions, and a shortcut to the history folder.

- The first changed save keeps the original version. Later explicit saves record changes to the content or captured resources, retaining up to the latest 10 versions per file. Saving unchanged content does not add a version.
- Select a version for static preview, read-only source, restore, or **Save this version as…**. A new file starts its own history rather than inheriting the original file's full history. Restore still handles current unsaved changes first.
- The default total limit is 500 MB in decimal units. Choose 500 MB, 1 GB, 2 GB, or a custom limit. Lowering it does not delete existing history. If storage is full, increase the limit or clear history before retrying.
- Removing a source or deleting the original in Finder does not automatically delete its history. If the original is missing, choose a new destination with **Save this version as…**. Cancel writes nothing; NUTBOOK does not recreate the old path automatically.
- Clearing history does not delete the current document or images still needed after a restore. The app handles recovered resources; users do not need to manage internal resource directories.

Ordinary HTML keeps full-body scrolling. Recognized presentations provide previous/next arrows and an editable page number (press Enter to jump) in the preview toolbar. Switching versions retains the same page identity where available, or falls back to the nearest valid page number.

HTML history previews do not execute scripts. **Script resources not verified** means static analysis cannot prove every runtime dependency; it does not mean a file is missing. Actual missing images or resources are reported separately. A snapshot uses only resources captured at save time, never a later file with the same name.

### Adjust Notes While Presenting

Click the pencil in the presenter's notes area to edit the current slide's notes. The same button becomes a save icon. Saving writes the notes to the file and records a version while audience playback continues. `Esc` cancels the current note edit. Changing slides or ending with unsaved notes offers save, discard, or keep editing. A− / A+ changes only the note text size in the presenter window.

## Keyboard Shortcuts

Use `Cmd` on macOS and `Ctrl` on Windows / Linux.

### Capture a NUT from another app

With NUTBOOK running, press `Control + N` on macOS or `Ctrl+Alt+N` on Windows. You can also choose **New NUT** from the NUTBOOK menu bar or system tray icon. Drag the small window to move it, or click the pin to keep it on top. Type your note, select its board, then press `Cmd/Ctrl+Enter` to save. The window closes by default. When pinned, it stays open with the saved note.

Closing the main window keeps NUTBOOK available. Choose **Quit NUTBOOK** from the icon menu to exit, release the shortcut, and discard any unsaved NUT text. If the menu reports that the shortcut is unavailable, use **New NUT** there. To retry the shortcut, release it in the other app and restart NUTBOOK.

### General

| Shortcut               | Action           | Context                                         |
| ---------------------- | ---------------- | ----------------------------------------------- |
| `Cmd/Ctrl + O`         | Add folder       | Connect a local directory to NUTBOOK            |
| `Cmd/Ctrl + Shift + O` | Add one file     | Connect one Markdown / HTML file                |
| `Cmd/Ctrl + R`         | Rescan library   | Synchronize additions, deletions, and changes   |
| `Cmd/Ctrl + B`         | Toggle sidebar   | Expand or collapse the left navigation          |
| `Cmd/Ctrl + 1`         | All Files        | Switch to the complete library                  |
| `Cmd/Ctrl + 2`         | Recent           | Switch to recently used content                 |
| `Cmd/Ctrl + 3`         | Favorites        | Switch to favorite content                      |
| `Cmd/Ctrl + Shift + B` | Markdown outline | Show or hide the outline while reading Markdown |

### Markdown Reading and Lightweight Editing

| Shortcut               | Action                       | Notes                                        |
| ---------------------- | ---------------------------- | -------------------------------------------- |
| `Cmd/Ctrl + Z`         | Undo                         | Undo the latest Markdown edit                |
| `Cmd/Ctrl + Shift + Z` | Redo                         | Restore the latest undone edit               |
| `Cmd/Ctrl + Y`         | Redo                         | Common Windows / Linux habit                 |
| `Cmd/Ctrl + X/C/V/A`   | Cut, copy, paste, select all | Use native text editing behavior             |
| `Enter`                | Apply link                   | Confirm the current link input               |
| `Esc`                  | Close link input             | Cancel link editing and return to the editor |

Bold, italic, inline code, strikethrough, links, headings, and table operations are handled mainly through the floating toolbar in the reading area.

### HTML Presentation

| Shortcut  | Action                        | Notes                                                     |
| --------- | ----------------------------- | --------------------------------------------------------- |
| `F`       | Toggle fullscreen             | Enter or exit window-level fullscreen in the HTML runtime |
| `S`       | Open presentation mode        | Open NUTBOOK native presentation preparation; requires the presentation protocol      |
| `←` / `→` | Previous / next page          | Forwarded to the current HTML page                        |
| `↑` / `↓` | Previous / next step          | Exact behavior is defined by the page                     |
| `Space`   | Next step or playback control | For pages that support Space                              |

Typing F or S while editing text will not unexpectedly open fullscreen or presentation mode.

### Export an HTML Presentation

For a regular HTML page, choose **More → Export Center** to export a PDF or long PNG. The preview shows the top of the page. PDFs use the print layout, and very long images are split into parts. PPTX requires a supported presentation.

On macOS or Windows, open a supported HTML presentation and choose **More → Export Center**. Preview individual slides, then choose PDF, a long PNG image, or PPTX. PDF offers copy and editing preferences, and PNG offers two resolutions. NUTBOOK uses an installed Chrome, Edge, or Chromium browser.

In PowerPoint, supported text and tables remain editable and images can be replaced individually. Charts with supported structured data can be updated through **Edit Data**. See the [chart data format](../contracts/html-pptx-chart-v1.md) for Agent-generated presentations.

## FAQ

**Is NUTBOOK a knowledge base?**

No. The current product focuses on discovering, reading, lightly editing, organizing, and presenting local AI artifacts.

**Can it manage ordinary files?**

You can connect local folders and individual files, but the supported formats and product focus remain Markdown / HTML artifacts generated by AI workflows.

**Does enabling an Agent integration import the whole project?**

No. An Agent project is a discovery scope. NUTBOOK only presents candidates within the artifact boundary and connects them after user confirmation.

**Can every HTML page be edited directly?**

Ordinary HTML can use an editable-copy path that preserves the original. Artifacts with the complete NUTBOOK editing protocol can be edited natively. NUTBOOK does not promise visual editing of arbitrary page layouts or scripts.

**Is it ready for large-scale team collaboration?**

Not currently. NUTBOOK is better suited to personal local workflows or lightweight use in small teams.

**How does it relate to AI tools?**

AI tools generate and modify content. NUTBOOK receives the resulting work so it can be discovered, connected, read, categorized, favorited, lightly edited, and presented.

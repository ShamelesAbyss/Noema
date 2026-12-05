# NOEMA Browser Extension (Chromium Manifest V3)

Let procedural NOEMA organisms inhabit real webpages without modifying remote websites or transmitting browsing data.

## Installation (Unpacked Developer Mode)

NOEMA's browser extension is distributed directly via source and GitHub Release archives; it is not currently published on the Chrome Web Store.

1. Download and extract `NOEMA-<version>-chromium-extension.zip` from the [GitHub Releases page](https://github.com/ShamelesAbyss/Noema/releases), or use the `extension/` folder from this repository.
2. Open `chrome://extensions` (or `edge://extensions`, `brave://extensions`).
3. Enable **Developer mode**.
4. Click **Load unpacked** and select the extracted `extension/` folder.
5. Navigate to any standard `http://` or `https://` webpage (such as Wikipedia, documentation, or an article), click the **NOEMA // Habitat** toolbar icon, and click **Release on Page**.

## Privacy & Safety Guarantees

- **Explicit User Activation:** Uses `activeTab` and `scripting` only when you click **Release on Page**. Restricted browser pages (`chrome://`, Web Store, `edge://`) fail gracefully.
- **Zero Remote Modification:** All visuals run inside an isolated Shadow-DOM canvas overlay. Remote DOM text is never altered, and no form submissions, purchases, or clicks are ever triggered.
- **Sensitive Regions Excluded:** Password fields, `<input>`, `<textarea>`, `<form>`, `[contenteditable]`, and credit-card/sensitive fields are strictly ignored.
- **Local-Only State:** Saved companions and settings stay in local browser storage (`chrome.storage.local`), and `.noema.json` files are portable with the NOEMA desktop Sanctuary.
- **Instant Recall:** Click **Recall & Restore** (in the popup or on the page's subtle overlay bar) to remove all NOEMA elements cleanly.

# Add shortcuts for an application

[中文](create-app-toml.md) · English

This example adds Firefox’s **New tab** action to WhyNoMe.

## 1. Choose the application and file

On a niri desktop, open the application and run `niri msg --json windows`. Find its window title and copy the exact `app_id`, including capitalization. This example uses `firefox`. On Windows, use a consistent application name as the search target.

Run `whynome init`, then `whynome paths` to locate the shortcuts directory. The default is `~/.config/whynome/shortcuts/` on Linux and `%APPDATA%\WhyNoMe\shortcuts\` on Windows. In PowerShell, run the executable from the extracted package as `.\whynome.exe`.

## 2. Create firefox.toml

Save the following as UTF-8. If the file already exists, append only the shortcut block and choose an unused ID.

```toml
schema_version = 1

[[shortcuts]]
id = "firefox.new-tab"
scope = "app:firefox"
keys = ["Ctrl+T"]
action = "New tab"
source = "Firefox application menu"
```

For each additional action, copy the block starting with `[[shortcuts]]`. Give it a unique lowercase ID, the actual keys, a short description, and the source you checked. The file needs one `schema_version` at the top. Use `tool:vim` for a terminal tool, or `desktop` for a desktop binding.

- Write a simultaneous chord as one string, such as `["Ctrl+Shift+T"]`.
- Write consecutive strokes as separate strings. Vim’s `gg` is `["G", "G"]`. Uppercase letters identify keys. Add `Shift` explicitly when required.
- Use names for punctuation. For example, `Super + /` is `["Super+Slash"]`. See the [format reference](shortcut-format.md) for supported names.

## 3. Verify and open search

```sh
whynome validate
whynome list --app firefox --query "New tab"
```

The output should include `Ctrl+T`, `New tab`, and `app:firefox`. Close and reopen the search window to load edits. On Linux, restart the tray application to refresh hold hints too. To change what a key does, edit the binding in the target application.

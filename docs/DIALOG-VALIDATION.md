# Bediz dialog checks

## Expected behavior

| Surface | Visible controls | Closing with X or Escape |
| --- | --- | --- |
| Read-only information, About, What's New | Close or Done, with a header close button | Return to the previous view. |
| Settings and Customize toolbar | Explain that changes take effect immediately. Provide Done. | Keep changes already made. |
| Rename, album details, shortcut, size, stamp and path text editors | Cancel plus a named action such as Rename, Save or Apply | Drop the draft. Leave the original and its undo history intact. |
| Move, delete, discard or recovery prompts | Name the consequence and offer a safe way back. Distinguish destructive actions visually. | Keep the files, edits and recovery copies. Do not start a job. |
| Help, search, command palette and pickers | A visible close or back control. The result itself can be the action. | Leave without activating a result. |
| Capture overlays and recording controls | Cancel during setup. Use Pause, Resume and Done where appropriate during capture. | Verify the action for the current phase. Closing a preview must never discard a recording. |
| Native macOS sheets and system file choosers | Use the system's sheet and button conventions. Sheets can omit a separate title-bar X. | Cancel the sheet without closing the parent window. |

## Regression checks

Run the following from the workspace on macOS and Windows.

```sh
cargo test --locked --bin myimage -- dialog_controls_close editor_dialog_buttons_close capture_preserves_the_shortcut canvas_dialog_relative_apply image_percent_dialog format_specific_controls native_panel_buttons_save_insert_search_rename_cancel_and_delete
```

The application dialog tests open temporary data, check accessible control names and button positions, and exercise X and Escape. The editor tests click the toolbar, stamp and path text controls. The specialized tests check saving, cancellation, undo and keyboard focus.

## Interactive checks for each platform

1. Open the dialog in a small window, then at the largest supported interface size. Verify the header remains reachable and the body scrolls to every action.
2. Try a pointer click, a touch tap where available, Tab and Shift+Tab. Check that focus stays in the front dialog. With a dropdown open, Escape should dismiss the dropdown first.
3. Change a value and try Cancel, X and Escape separately. Reopen and check the result against the table. Repeat with the primary action, including invalid and empty inputs. A failed save should keep the draft available.
4. Check the system open, save and print dialogs. On macOS also check the video export, design and subtitle sheets. Cancel with Escape and with the visible button, then verify a successful action with a temporary document.
5. Check the floating capture panel and active recording controls separately. Passive guide, camera and magnifier windows should remain controlled by their owner.

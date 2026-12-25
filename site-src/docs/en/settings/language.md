---
title: Language and preferences
description: Switch Mbox Viewer between English and French, show or hide the reading pane and decide whether remote images load in HTML emails.
section: settings
order: 1
updated: 2026-12-02
related:
  - settings/reference
  - reading/reading-pane
  - mcp/claude-desktop
screenshots:
  - file: settings-language.png
    alt: Mbox Viewer Settings dialog with the Language options System default, English and Français, and the Reading options below them
    caption: The Language and Reading sections sit at the top of the Settings dialog.
faq:
  - q: Which languages does Mbox Viewer support?
    a: >-
      Mbox Viewer is available in English and French. The **Language** section of Settings offers
      **System default**, **English** and **Français**.
  - q: How does System default choose the language?
    a: >-
      It picks French when the language of your operating system starts with `fr`, and English in
      every other case. A system set to German or Spanish therefore shows the app in English.
  - q: Do I need to restart the app after changing the language?
    a: >-
      No. The new language applies as soon as you click the option. The interface, the native menus
      and the native dialogs all switch at once.
  - q: Does the language setting translate my emails?
    a: >-
      No. The setting changes the interface of the app and the format of dates and numbers. The
      subject, body and attachments of each message stay as they were written.
  - q: Where is the language choice saved?
    a: >-
      The choice is saved in `settings.json` in the app data folder. On macOS that folder is
      `~/Library/Application Support/com.mboxviewer.viewer/`, and on Windows it is
      `%LOCALAPPDATA%\com.mboxviewer.viewer\`.
  - q: Do search operators change when the interface is in French?
    a: >-
      No. Operators such as `from:`, `subject:` and `has:attachment` keep the same names in both
      languages. The system labels accept English and French names in any language, so `in:sent`
      also finds messages labelled Envoyés.
  - q: Why are remote images not shown in my emails?
    a: >-
      Mbox Viewer blocks images loaded from the Internet by default to protect your privacy. Click
      **Show images** above a message to load them for that message, or tick **Always show remote
      images** in Settings to stop blocking them.
  - q: How do I get the reading pane back after hiding it?
    a: >-
      Tick **Show the reading pane** in the **Reading** section of Settings. The **Show reading
      pane** button in the top bar does the same thing.
  - q: Is there a dark mode?
    a: >-
      Yes. Mbox Viewer follows the light or dark appearance of your operating system. The app has no
      separate theme setting, so you change the appearance in the system settings.
  - q: Are the reading options stored in settings.json too?
    a: >-
      No. **Show the reading pane** and **Always show remote images** are stored in the local storage
      of the app window. Only the language and the MCP server options go into `settings.json`.
---

Mbox Viewer shows its interface in English or French. By default it follows the language of your
operating system, and the **Language** section of **Settings** lets you force one of the two. The
same dialog holds two reading preferences. One shows or hides the reading pane, and the other
decides whether remote images load in HTML emails.

## How do I open Settings?

You can open the Settings dialog in three ways.

- Click the gear button at the right end of the top bar.
- On macOS, choose **Mbox Viewer › Preferences…** or press `⌘,`.
- On Windows, choose **File › Settings…** or press `Ctrl+,`.

Press `Esc` or click the close button in the top right corner to close the dialog. Every option
is saved as soon as you change it, so the dialog has no Save button.

<!-- screenshot: settings-language.png -->

## How do I change the language?

1. Open **Settings**.
2. In the **Language** section, click **English** or **Français**.
3. The whole app switches at once. You do not need to restart it.

To go back to automatic detection, click **System default**. The label shows in parentheses the
language that the system currently resolves to. On an English system it reads **System default
(English)**.

The hint under the options reads "Applies right away to the whole app, menus included." The
choice is saved in `settings.json` and comes back the next time you open the app.

## What does the language setting change?

The setting changes every text that the app itself writes.

| Part of the app | What changes |
|---|---|
| Interface | Buttons, menus inside the window, dialogs, the help dialog and error messages use the chosen language. |
| Native menus | The menu bar is rebuilt in the new language. On macOS **Preferences…** becomes **Préférences…**, and on Windows **Settings…** becomes **Paramètres…**. |
| Native dialogs | The file dialog that opens mbox files shows its title in the chosen language. |
| Dates and numbers | Dates, times and numbers follow the conventions of the chosen language. |

Some things never depend on the interface language. The content of your messages stays as it was
written. Gmail labels keep the names they had in the export. Search operators such as `from:` and
`label:` have the same names in English and in French.

> Note: `is:` and `in:` accept English and French label names in every interface language. The
> query `in:sent` finds messages labelled Sent, Envoyés or Messages envoyés, and `in:trash` finds
> Trash and Corbeille.

## How does System default pick a language?

**System default** reads the preferred language of your operating system. When that language
starts with `fr` (such as `fr-FR` or `fr-CA`), the app uses French. In every other case it uses
English. The native menus follow the same rule as the window.

If your system language is French but you want the app in English, choose **English** in
Settings. The explicit choice always wins over the system language.

## How do I show or hide the reading pane?

The **Reading** section of Settings has a **Show the reading pane** checkbox, which is ticked by
default.

- When it is ticked, the message list and the reading pane share the window. The message you
  select opens on the right.
- When it is unticked, the message list takes the full width. Opening a message replaces the list,
  and `Esc` brings the list back.

The button next to **Open** in the top bar toggles the same preference. Its tooltip reads
**Hide reading pane** or **Show reading pane**.
Everything the pane shows is listed in [The reading pane](/docs/reading/reading-pane).

## Should I allow remote images?

Leave remote images blocked unless you need them. HTML emails often load images from the
Internet, and a sender can use such an image to learn that you opened the message.

By default the reading pane blocks these images and shows a notice with two buttons.

- **Show images** loads the images of the current message only.
- **Always show images** turns blocking off for every message. It ticks **Always show remote
  images** in Settings.

> Warning: With **Always show remote images** ticked, opening an old newsletter or marketing email
> can still contact the tracking server of its sender. Untick the option in Settings to block
> remote images again.

Images attached to the message itself are not remote. They always display, because they come from
the mbox file and need no network connection.

## Where are these preferences stored?

The language is stored in `settings.json` in the app data folder, together with the options of the
MCP server. The two reading preferences live in the local storage of the app window, so they never
appear in `settings.json`. The [Settings reference](/docs/settings/reference#where-are-settings-stored)
lists every location and every field.

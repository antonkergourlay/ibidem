---
title: Dynamic folders
description: A dynamic folder in Mbox Viewer is a saved search. Its messages follow the query, and the app refreshes it after a reindex or a change of the tags it names.
section: sort-and-classify
order: 3
updated: 2026-12-06
published: 2026-12-03
related:
  - sort-and-classify/virtual-folders
  - search/save-a-search-as-a-folder
  - sort-and-classify/export-messages
  - search/operators
  - command-line/tags-and-folders
screenshots:
  - file: edit-query-dialog.png
    alt: >-
      The dialog titled Edit the query of “Atlas files” holds a query on the Projects/Atlas label
      and the sender Olivia. Below the field, a line says that 2 messages match now.
    caption: >-
      The count under the query follows each change, so you see the size of the folder before you
      save it.
  - file: dynamic-folder-row.png
    alt: >-
      The sidebar of Mbox Viewer lists the dynamic folder Atlas files above the static folder Trips.
      The pointer rests on the Atlas files row, which shows its refresh button and its menu button.
    caption: >-
      A dynamic folder has its own icon, and its refresh button appears when the pointer rests on
      its row.
  - file: folder-context-menu.png
    alt: >-
      The context menu of the dynamic folder Atlas files is open in the sidebar. It offers Refresh,
      Edit query… and Rename at the top, the two export entries in the middle and Delete… at the
      bottom.
    caption: >-
      A right-click on a dynamic folder opens the menu that the table above describes.
faq:
  - q: What is a dynamic folder?
    a: >-
      A dynamic folder is a virtual folder defined by a search query. Its messages are the results
      of that query at its last refresh, and the app refreshes it when the results may have changed.
  - q: How is a dynamic folder different from a static folder?
    a: >-
      You fill a static folder by hand and it never changes on its own. A dynamic folder takes its
      messages from its query, so you edit the query instead of adding or removing messages.
  - q: Does a dynamic folder refresh on a timer?
    a: >-
      No. The results of a query change only after a reindex of the mailbox or a change of the tags
      or folders that the query names, so the app checks for those events instead of searching
      again every few minutes.
  - q: How do I refresh a dynamic folder by hand?
    a: >-
      Click the refresh button on its row in the sidebar, or right-click it and choose **Refresh**.
      A manual refresh always runs the query again, even when nothing seems to have changed.
  - q: Why can I not drop messages on a dynamic folder?
    a: >-
      The query decides which messages a dynamic folder holds, so the app refuses a drop on it. In
      **Add to folder**, a dynamic folder appears greyed out with a hint. Edit the query with
      **Edit query…** to change its content.
  - q: How many messages can a dynamic folder hold?
    a: >-
      A dynamic folder holds up to 500,000 messages. When its query returns more, the refresh fails
      with "Too many results", and the folder keeps the messages of its last successful refresh.
  - q: Can a dynamic folder use another folder in its query?
    a: >-
      Yes. A query such as `folder:Invoices -tag:paid` works, and the app refreshes the folders it
      depends on first. A query cannot name its own folder, and two dynamic folders cannot depend on
      each other.
  - q: Why does a dynamic folder show a warning icon?
    a: >-
      Its last refresh failed, or its content may be out of date. The tooltip of the icon gives the
      reason, such as a query that returns too many results, and **Refresh** tries again.
  - q: Does a query with newer_than update itself every day?
    a: >-
      No. The app evaluates `newer_than:` and `older_than:` at each refresh, and the passing of time
      does not trigger one. Click the refresh button when you want the folder to follow the date.
  - q: Can an AI agent or the command line see dynamic folders?
    a: >-
      Yes. The MCP tool `list_tags_and_folders`, the resource `mbox://<mailbox id>/folders` and the
      command `--tags-and-folders` all give the kind and the query of each folder. They read the
      messages stored at the last refresh. The MCP server never refreshes a folder, and the command
      line refreshes one only when you run `--refresh-folders` or change a folder with it.
  - q: Can I create a dynamic folder from the command line?
    a: >-
      Yes. Run `mbox-viewer --create-dynamic-folder "All mail" Invoices --query 'subject:invoice'`.
      The command `--set-folder-query` changes the query, and `--refresh-folders` brings the
      out-of-date folders up to date. These commands work while the app is open.
---

A dynamic folder is a virtual folder whose content comes from a saved search. You give it a name
and a query, such as `from:olivia has:attachment`, and the folder holds every message that matches
that query. The app runs the query again when the results may have changed, that is after a
reindex of the mailbox or after a change of a tag or folder that the query names. You can also
refresh it by hand at any time. Dynamic folders need Mbox Viewer 0.7.0 or later.

## How is a dynamic folder different from a static folder?

Every folder of a mailbox has one of two kinds. The folders that existed before version 0.7.0 are
static folders.

| | Static folder | Dynamic folder |
|---|---|---|
| What decides its messages | You, with **Save to folder**, drag and drop or **Add to folder** | Its query |
| Changes on its own | Never | After a reindex or a change of the tags or folders that its query names |
| Add or remove messages by hand | Yes | No: edit the query instead |
| Icon in the sidebar | The folder icon | The dynamic folder icon, with a refresh button on the row |
| Works in `folder:"Name"` searches | Yes | Yes |
| Can be renamed, exported and deleted | Yes | Yes |

Both kinds are stored the same way. The app saves the messages of a dynamic folder at each
refresh, so `folder:"Name"`, the counts in the sidebar, the MCP server and the command line work on
it exactly as on a static folder. The [Virtual folders](/docs/sort-and-classify/virtual-folders)
page describes static folders.

## How do I create a dynamic folder?

You can start from the sidebar, with or without a search:

1. Click the **+** button next to **Folders** in the sidebar.
2. Type the name of the folder.
3. Switch the kind from **Static** to **Dynamic**.
4. Type the query. `label:Invoices -tag:paid` is an example. The dialog counts the matching
   messages while you type.
5. Click **Create**.

You can also start from a search:

1. Type a query in the search bar and wait for the results.
2. Click **Save to folder** in the header of the message list.
3. Choose **Save search as dynamic folder…**.
4. Check the proposed name, then click **Create**.

In both cases, the app creates the folder, runs the query once and fills the folder with its
results. The mailbox must be ready, which means that its indexing has finished. The folder then
appears under **Folders** in the sidebar with its count. **Save to folder** › **New folder…** opens
the same dialog as the **+** button, with the query of the search already filled in.

## How do I edit the query?

1. Right-click the dynamic folder in the sidebar, or click its **…** button.
2. Choose **Edit query…**.
3. Change the query. The dialog counts the matching messages while you type.
4. Click **Save**.

The app refreshes the folder at once with the new query. The query accepts every operator of the
search bar, and the [operators reference](/docs/search/operators) lists them. It follows three rules:

- The query cannot name the folder itself, either as `folder:"Its name"` or by its id. The app
  refuses it with a message that names the folder.
- A query can name other folders, static or dynamic. When two dynamic folders would depend on each
  other, directly or through a chain, the app refuses the query and names a folder of the loop. A
  rename that would close such a loop is refused in the same way.
- The query cannot be empty, it holds 2,000 characters at most, and it can return 500,000
  messages at most. A query with more results is refused, and the folder is not created or not
  changed.

When the query names the folder itself, the dialog shows the refusal in place of the count, and
the **Save** or **Create** button stays disabled.

<!-- screenshot: edit-query-dialog.png -->

## When does a dynamic folder refresh?

A dynamic folder refreshes only when its results may have changed. At each refresh, the app
records with the folder the generation of the index, which changes when the mailbox is indexed
again. It also records which tags and folders the `tag:` and `folder:` terms of the query name, and
the time of the refresh.

When you select a mailbox, after a reindex and after each change of a tag or a folder, the app
checks each dynamic folder against what it recorded. A folder whose inputs changed is stale, and
the app runs its query again. Any other folder keeps its messages, and no search runs. A folder's
own refresh never makes it stale again.

These events make a dynamic folder stale:

- the mailbox is indexed again, for example after **Index needs rebuilding** or after the file
  changed;
- a tag or folder that the query names gains or loses messages, for example when you add the tag
  to a message;
- a `tag:` or `folder:` term of the query now names another tag or folder, because one was created,
  renamed or deleted.

Other changes leave the folder alone. A query such as `tag:Work` stays fresh when you tag a message
with another tag or create a folder with another name. A query without `tag:` and `folder:` depends
only on the index. When a dynamic folder names another dynamic folder, the app refreshes that
folder first, so a chain of dynamic folders is always refreshed in the right order. The app does not
refresh the folders of a mailbox that is not ready, for example while it is being indexed or when
its file is missing.

## Why is there no automatic refresh on a timer?

The `.mbox` file is read-only, and the index changes only when you reindex the mailbox. Tags and
folders change only when you or an AI agent change them. Between two of these events, a query
returns the same messages, so a timer would repeat the same search for nothing. On a mailbox of
several gigabytes, each needless search would also cost time and battery.

The one exception is a query that uses the current date, such as `newer_than:30d` or
`older_than:1y`. The app evaluates the date at each refresh, and the clock alone does not start
one. Refresh such a folder by hand when you want it to follow the date.

## How do I refresh a dynamic folder by hand?

Use one of these two methods:

- Click the refresh button on the row of the folder in the sidebar. The button appears on dynamic
  folders only.
- Right-click the folder and choose **Refresh**.

A manual refresh always runs the query again, even when the folder is not stale. The count of the
folder changes when the refresh ends.

<!-- screenshot: dynamic-folder-row.png -->

## What does the warning icon on a folder mean?

A warning icon appears on a dynamic folder in two cases. Hover over it to read the reason.

| Case | Tooltip | What to do |
|---|---|---|
| The last refresh failed | The error, such as "Too many results (612,000) for a folder (max 500,000)" | Narrow the query with **Edit query…**, then save it. |
| The folder is stale and has not been refreshed yet | The content may be out of date | Click the refresh button. |

After a failed refresh, the folder keeps the messages of its last successful refresh. The error
disappears at the next successful refresh.

## What can I do with a dynamic folder?

| Item of the context menu | Effect |
|---|---|
| **Refresh** | Runs the query again and updates the messages of the folder. |
| **Edit query…** | Opens the query with a live count of the matching messages. |
| **Rename** | Edits the name in place. Queries of other folders that mention it are rewritten. |
| **Export as .mbox…** | Writes the messages of the folder into one `.mbox` file. |
| **Export as a zip of .eml…** | Writes one `.eml` file per message into a zip file. |
| **Delete…** | Deletes the folder after a confirmation. The messages stay in the mailbox. |

The app refuses a drop of messages on a dynamic folder with a hint that says to edit the query. In
**Add to folder** and **Save to folder**, a dynamic folder appears greyed out with the same hint.
Inside a dynamic folder, the context menu of a message does not offer **Remove from “Name”**.
[Export messages](/docs/sort-and-classify/export-messages) describes the two export formats.

<!-- screenshot: folder-context-menu.png -->

## Where are dynamic folders stored?

Dynamic folders live in the same file as static folders and tags. That file is
`annotations/<mailbox id>.json` in the app data folder. The file holds the query, the kind, the
messages of the last refresh and what the app recorded at that refresh. Your `.mbox` file is never
modified.

While a mailbox has a dynamic folder, its file uses format version 2. Versions before 0.7.0 do not
read that format, so they cannot drop the queries of your dynamic folders by mistake. A Claude
Desktop extension exported by an earlier version reports the tags and folders of that mailbox as
unavailable, so export the extension again from Mbox Viewer 0.7.0 or later. The
[limits page](/docs/about/limits) describes what happens if you go back to an earlier version.

> Warning: Back up the `annotations` folder if your folders matter to you. A dynamic folder can be
> refilled from its query, but the query itself exists only in that file.

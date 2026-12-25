# Website documentation (docs section) design

Date: 2026-12-02. Status: approved for implementation. No em dash in this document.

## 1. Goal

A documentation section on the website (https://baptgb.github.io/mbox-viewer/) with many pages,
a sidebar menu, English and French versions, screenshots, a FAQ of at least eight questions on
every page, an up-to-date sitemap, and content shaped for answer engines (Google AI Overviews,
ChatGPT search, Perplexity, Claude): clear question headings, direct answers, structured data,
an `llms.txt` index. The home page keeps its structure but its copy is rewritten to remove the
recognisable machine phrasing described in section 5.

## 2. Architecture

- Source: Markdown with front matter under `site-src/docs/<lang>/<section>/<slug>.md`
  (`lang` = `en` or `fr`). Front matter: `title`, `description` (under 160 characters),
  `section`, `order`, `updated` (ISO date), `faq` (list of `q` / `a` pairs, at least eight),
  optional `related` (slugs), optional `screenshots` (file names in `site/docs/img/` with alt).
- Generator: `scripts/build-docs.cjs` (Node 22, `marked` as a devDependency, nothing else):
  reads the sources, renders each page with a shared template (header with the site nav, left
  sidebar listing every section and page of the current language with the current page marked,
  breadcrumbs, main content, "On this page" list of h2, the FAQ as `details`/`summary`
  accordions, "Related" links, "Last updated", "Edit this page on GitHub" link, footer),
  writes `site/docs/<section>/<slug>.html` (EN) and `site/fr/docs/<section>/<slug>.html` (FR),
  the hub pages `site/docs/index.html` and `site/fr/docs/index.html`, the sitemap
  (`site/sitemap.xml` regenerated with every page, lastmod from `updated`, hreflang
  alternates), `site/llms.txt` (index of every page with its description, per the llms.txt
  convention) and `site/llms-full.txt` (the plain text of every English page), and checks the
  rules of section 5 (the build fails on a violation). The placeholder `{{version}}` in a source
  becomes the version of `package.json`, which the build also writes into the home pages; a page
  that names another version as the current one fails the build, and `scripts/check-versions.cjs`
  (`npm run check:versions`, run by the CI and by the release workflow) applies the same rule to
  the README, the home pages and the generated site, next to the manifests and the CHANGELOG.
- Deployment: `.github/workflows/pages.yml` runs `npm ci` and `node scripts/build-docs.cjs`
  before uploading `site/`; generated files are committed too so the site works without the
  build for a quick look (the build is deterministic).
- Styling: `site/style.css` extended with the docs layout (sidebar collapses into a menu
  button under 900 px, sticky sidebar on desktop, readable 70 ch measure, code blocks, tables,
  callouts `note` / `warning`, screenshot figures with captions), light and dark.

## 3. Information architecture (English titles; French mirrors them)

Getting started: Install on macOS; Install on Windows; Open your first mbox; Export your mail
from Gmail (Takeout); Export from Thunderbird; Export from Apple Mail; Where your data lives;
Keyboard shortcuts (moved from Sort and classify on 2026-12-08; the old address redirects).
Search: Search basics; Operators reference; Dates, sizes and attachments; Gmail labels and
system labels; Save a search as a folder.
Sort and classify: Tags; Virtual folders; Select several messages, drag and drop.
Reading: The reading pane; Attachments; Conversations and threads; Copy addresses and open links.
AI agents (MCP): What the MCP server does; Set up Claude Desktop (with screenshots of the
Settings section and of the exported bundle flow); Set up Claude Code; Set up Cursor and other
clients; Permissions and the security model; Tools reference; Audit log.
Settings: Language and preferences; Settings reference.
Troubleshooting: The app does not open; Indexing problems; Search finds nothing; MCP problems;
Report a problem (GitHub issues and discussions, what to include, the log locations).
About: Privacy; Limits and known issues; Changelog pointer; Build from source.

About 35 pages per language. Every page has at least eight FAQ entries that answer real
questions a user would type, with direct answers in the first sentence.

## 4. Answer-engine optimisation (GEO)

- One h1 per page; h2 headings phrased as the questions people ask when they fit; the first
  paragraph answers the page's question directly; short paragraphs; tables for references.
- JSON-LD per page: `TechArticle` (headline, description, dateModified, author, inLanguage),
  `BreadcrumbList`, `FAQPage` with the page's FAQ; the hub pages use `CollectionPage`.
- `rel=canonical`, `hreflang` en / fr / x-default on every page, Open Graph and Twitter tags,
  descriptive `title` under 60 characters.
- `robots.txt` allows every crawler including AI crawlers (GPTBot, ClaudeBot, PerplexityBot,
  Google-Extended) and lists the sitemap; `llms.txt` and `llms-full.txt` at the site root.
- Internal links between related pages; consistent terminology (mailbox, label, tag, virtual
  folder, reading pane, MCP server, bundle); the product name written "Mbox Viewer".
- The home page links to the docs hub and to the five most useful pages.

## 5. Writing rules (enforced by the build and by the reviewer)

- No em dash (U+2014) anywhere.
- No sentence made of a noun phrase followed by a comma and a trailing fragment that ends the
  sentence, such as "Gmail-style operators, highlighted results." or "Labels, tags and folders in
  the sidebar, the message open on the right." Write full sentences with a verb: "The sidebar
  lists labels, tags and folders. The message you select opens on the right."
- No enumeration sentence of the form "A, B, C and D, never E." Split it.
- No "compact answers:" style colon lists inside a sentence; use a real list or a table.
- Avoid stock openers ("In today's world", "Whether you are", "Let's dive in"), avoid "seamless",
  "robust", "powerful", "effortlessly", "simply", "just", "leverage", "unlock".
- Prefer concrete verbs and numbers. Say what happens, not how great it is.
- Each FAQ answer starts with the direct answer, then one or two sentences of detail.
- French pages are written in natural French, not translated word for word; typography with
  non-breaking spaces before `:` `;` `!` `?` and French quotation marks.
- The build rejects: em dashes, sentences matching the comma-fragment pattern (a sentence whose
  last clause after the final comma has no verb; implemented as a heuristic list of patterns
  plus a reviewer pass), pages with fewer than eight FAQ entries, missing front matter fields,
  broken internal links, images without alt text.

## 6. Screenshots

Generated by `scripts/screenshots.cjs` extended with docs captures from the demo interface:
the Settings dialog with the MCP section (enabled, mailboxes ticked, export button), the
language setting, the advanced search popover, the tag picker, the context menu, the virtual
folder "save" menu, the help dialog, light theme, 1280 wide, English, plus the same MCP
captures in French for the French pages. Claude Desktop screens cannot be captured
automatically; those steps are described in text with the exact menu labels, and the page
leaves a place for a screenshot the maintainer can add later.

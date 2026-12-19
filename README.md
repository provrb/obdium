# OBDium User Manual

The source of <https://provrb.github.io/obdium/>. Plain HTML, CSS and JavaScript with no build step. Pages are written in Markdown and rendered in the browser by `site.js`.

## Before you start

To fix or write one page you only need a GitHub account: use the "Edit" button on that page of the site.

To work on the manual on your own computer you need:

- Git, and this repository checked out on the `gh-pages` branch. The manual lives only on that branch; `main` holds the app.
- Python 3, to preview the site. Nothing else is installed or built.
- Any text editor.

Opening `index.html` straight from the folder shows empty pages, because each page loads its Markdown file through a web server. Use the preview below.

Read the [contributing guidelines](https://github.com/provrb/obdium/blob/main/CONTRIBUTING.md) before opening a pull request.

## Preview

```
python -m http.server 4174 --bind 127.0.0.1
```

Then open <http://localhost:4174/>.

## Writing a page

Each page is a `.md` file. Open it and write under the title. A file with only a title shows as "not written yet".

No setup is needed to change one page. Every page on the site has an "Edit page" link that opens its `.md` file in GitHub's editor. Write, use the Preview tab to check it, then propose the change. GitHub makes the fork and pull request for you.

Supported Markdown:

| Markdown | Result |
| --- | --- |
| `# Title` | Page title. One per page, on the first line |
| `## Heading`, `### Heading` | Sections. They appear under "On this page" |
| Blank line | New paragraph. The first one under the title is the intro |
| `**bold**`, `*italic*`, `` `code` `` | Inline styles |
| `[text](other_page.md)` | Link. Link to the `.md` file, not `.html` |
| `![alt](../assets/picture.png)` | Image |
| `- item`, `1. item` | Lists. Indent two spaces to nest |
| `\| a \| b \|` with a `\| --- \| --- \|` row | Table |
| ```` ``` ```` | Code block, closed by another ```` ``` ```` |
| `> text` | Note. Start with `**Title**` to give it a title |
| `> [!WARNING]` then `> text` | Warning note |
| `---` | Horizontal rule |

Tables and code blocks do not work inside a list item. Put them after the list.

HTML also works inside Markdown. The manual uses:

- `<kbd>Ctrl K</kbd>` for keys
- `<small>text</small>` for a second, smaller line in a table cell
- `<span class="tag good">text</span>` or `tag warn` for a green or amber status

## Adding a page

1. Create `section_folder/page_name.md` with a `# Title`.
2. Copy any `.html` file in that folder to `page_name.html`. Change its `<title>` and the file name in its comment. Nothing else in it needs editing.
3. Add the page to `SECTIONS` at the top of `site.js`.

The page then appears in the page list, the home page, previous/next links and search.

Pages about OBDium Alterra go in `alterra/` and the "OBDium Alterra" section. The other sections are for OBDium 1.x.

## The banner

The line above the top bar is `BANNER` in `site.js`. Closing it is remembered in the browser. Give it a new `id` to show it again to people who closed it, or set `BANNER` to `null` to remove it. Keep the text short: it has to fit on one line.

## Files

| File | Purpose |
| --- | --- |
| `site.js` | Shared page parts, search, and the Markdown reader |
| `docs.css` | All styles |
| `404.html` | Shown for missing addresses |
| `assets/` | Fonts, their licences and the app icon |

# IngUn Office website (ingun-office.vercel.app)

The pages changed for the download buttons and the new logos:

- `index.html`: new logos, download section text, `dl.css`.
- `app.js`: a download button for each app on each system.
- `release.js`: where the downloads come from. Files are attached to the
  latest GitHub release under names that never change, for example
  `IngUn-Kean-Windows-x64-Setup.exe`, so the links stay right for every
  release.
- `dl.css`: styles for the download buttons.
- `img/`: the logos, cut from the art in `assets/logos/` (art unchanged).
  `*-icon.png` is the picture without the name, for small spots.

The other pages of the site (manual, board, admin, privacy and their CSS
and JS) are unchanged and are not in this folder. When you deploy the site
from your own copy, add these files to it so the changes stay.

## Manuals (0.1.5)

- `manual/content.py` holds the text of the Kean, Kid and Kui manuals.
  `python3 manual/build_manuals.py` writes `manual/manual-data.json` and the
  Word and PDF files (`IngUn-*-Manual.docx`, `.pdf`).
- On the site, `/manual/kean`, `/manual/kid`, `/manual/kui` and `/manual/all`
  serve `manual/shell.html` (deployed as `manual/view.html`), which loads
  `manual/view.html` from this repository through `/manual/page.txt`; that page
  reads `/manual/data.json`. `vercel.json` maps these paths and the downloads to
  the files in this repository at a fixed commit; change that commit in
  `vercel.json` when the manuals change.
- The interactive manual at `/manual` is unchanged.

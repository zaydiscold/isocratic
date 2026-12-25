#!/bin/sh
# Puts together what the website serves: the app, and for programs that read rather than click,
# robots.txt, llms.txt, a sitemap and the documentation as plain text.
set -e
cd "$(dirname "$0")/.."
rm -rf dist/site
mkdir -p dist/site/docs
# The page with its engine beside it, and the single file to keep for offline use.
cp dist/web/* dist/isocratic.html dist/site/
cp docs/images/social.png apps/site/robots.txt llms.txt LICENSE CITATION.cff *.md dist/site/
for f in crates/cli/font/OFL.txt crates/core/tests/fixtures/README.md; do mkdir -p "dist/site/$(dirname $f)" && cp $f dist/site/$f; done
cp -R docs/*.md docs/images docs/skill dist/site/docs/
python3 scripts/notices.py > dist/site/licences.txt
{
  echo '<?xml version="1.0" encoding="UTF-8"?>'
  echo '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">'
  (cd dist/site && ls llms.txt *.md docs/*.md docs/skill/*.md) | sed 's|.*|  <url><loc>https://isocratic.zayd.wtf/&</loc></url>|' | sed '1i\
  <url><loc>https://isocratic.zayd.wtf/</loc></url>
'
  echo '</urlset>'
} > dist/site/sitemap.xml

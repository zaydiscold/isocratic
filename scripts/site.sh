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
cp -R docs/*.md docs/images docs/skill docs/inside dist/site/docs/
cp -R licenses dist/site/; mkdir -p dist/site/bench/results/release; cp bench/results/release/*.md dist/site/bench/results/release/
cat THIRD_PARTY.md licenses/* > dist/site/licences.txt
{
  echo '<?xml version="1.0" encoding="UTF-8"?>'
  echo '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">'
  (cd dist/site && ls llms.txt *.md docs/*.md docs/inside/*.md docs/skill/*.md) | sed 's|.*|  <url><loc>https://isocratic.zayd.wtf/&</loc></url>|' | sed '1i\
  <url><loc>https://isocratic.zayd.wtf/</loc></url>
'
  echo '</urlset>'
} > dist/site/sitemap.xml

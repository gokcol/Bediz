"""Build the public site from approved release information only."""
import json
from hashlib import sha256
import re
import shutil
from html import escape
from pathlib import Path

import features
import guides
import previews

ROOT = Path(__file__).resolve().parent
OUT = ROOT.parent / 'dist' / 'bediz-site'
OUT.mkdir(parents=True, exist_ok=True)
ORIGIN = 'https://bediz.gokcol.online'
GH = 'https://github.com/gokcol/Bediz'
STORE = 'https://apps.microsoft.com/detail/9PL3HWB23J38'
EMAIL = 'orhan.gokcol@hotmail.com'
RELEASE = '6.1.0'
BUILD = 288
TAG = f'v{RELEASE}-build{BUILD}'
URL = f'{GH}/releases/download/{TAG}/Bediz-{RELEASE}-build{BUILD}-'
lessons = json.loads((ROOT/'lessons.json').read_text())
nav = {'features':'Features','library':'Library','annotations':'Annotations','help':'Learn','releases':'What’s new','support':'Support','download':'Download'}
titles = {'':'Bediz – Screenshot & Screen Recorder','privacy':'Privacy policy','404':'Page not found',
          **nav, 'help':'Video tutorials and help'}
icons = {'play':'M8 5v14l11-7z', 'next':'M4 12h16m-7-7 7 7-7 7','download':'M12 3v12m-5-5 5 5 5-5M4 15v5h16v-5',
         'capture':'M9 3H3v6m12-6h6v6M3 15v6h6m6 0h6v-6M7 8h10v8H7z',
         'mark':'M3 21l2-6L17 3l4 4L9 19zM14 6l4 4',
         'record':'M3 5h12v14H3zM15 10l6-4v12l-6-4',
         'library':'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
         'album':'M3 4h7l2 3h9v13H3zM8 13h8m-8 3h5',
         'sound':'M3 10v4m4-8v12m5-15v18m5-14v10m4-7v4',
         'ocr':'M8 3H3v5m13-5h5v5M3 16v5h5m8 0h5v-5M8 9V7h8v2m-4-2v10m-2 0h4',
         'cutout':'M3 7V4h3m5 0h2m5 0h3v3M3 11v2m18-2v2M3 17v3h3m12 0h3v-3M7 16l5-8 5 8z',
         'search':'M18 10a8 8 0 1 1-16 0 8 8 0 1 1 16 0m-2 6 6 6',
         'pan':'M12 2v20M2 12h20M9 5l3-3 3 3M9 19l3 3 3-3M5 9l-3 3 3 3m14-6 3 3-3 3',
         'arrow':'M4 20 20 4M7 4h13v13','bubble':'M3 4h18v12H10l-6 5v-5H3z',
         'steps':'M4 6h1v4M10 8h10M3 15q3-3 3 0l-3 3h3m4-2h10',
         'original':'M3 4h18v16H3zM3 17l6-6 4 4 3-3 5 5M15 8h1',
         'blur':'M4 5h.5M11 5h.5M18 5h.5M7 12h.5M14 12h.5M21 12h.5M4 19h.5M11 19h.5M18 19h.5',
         'edit':'M6 2v16h16M2 6h16v16M13 11 21 3',
         'film':'M3 4h18v16H3zM3 8h18M3 16h18M8 4v4m8-4v4M8 16v4m8-4v4',
         'tune':'M2 7h4m6 0h10M2 17h10m6 0h4M6 7a3 3 0 1 0 6 0 3 3 0 1 0-6 0M12 17a3 3 0 1 0 6 0 3 3 0 1 0-6 0',
         'pair':'M3 4h18v16H3zM12 4v16','stack':'M3 4h18v16H3zM3 12h18',
         'vertical':'M12 2v20M8 6l4-4 4 4M8 18l4 4 4-4',
         'horizontal':'M2 12h20M6 8l-4 4 4 4m12-8 4 4-4 4',
         'close':'M5 5l14 14M5 19L19 5','menu':'M3 6h18M3 12h18M3 18h18'}


def icon(key):
    return f'<svg viewBox="0 0 24 24" aria-hidden="true" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="{icons[key]}"/></svg>'


def shot(name, alt, eager=False):
    return f'<img src="/assets/{name}.webp" width="1664" height="1040" alt="{alt}" loading="{"eager" if eager else "lazy"}">'


def cta(label='Download Bediz'):
    return f'<a class="btn" href="/download/">{icon("download")}{label}</a>'


def link(path, label):
    return f'<a class="link" href="{path}">{label} {icon("next")}</a>'


def intro(eyebrow, title, text):
    return f'<section class="intro"><span class="tag">{eyebrow}</span><h1>{title}</h1><p>{text}</p></section>'


def asset_url(filename):
    digest = sha256((ROOT / 'assets' / filename).read_bytes()).hexdigest()[:12]
    return f'/assets/{filename}?v={digest}'


def page(slug, body, description):
    folder = OUT / slug if slug != '404' else OUT
    folder.mkdir(exist_ok=True)
    active = ' aria-current="page"'
    links = ''.join(f'<a href="/{key}/"{active if slug==key else ""}>{name}</a>' for key, name in nav.items())
    logo = '<a class="brand" href="/"><img src="/assets/bediz.png" width="42" height="42" alt="">Bediz</a>'
    title = titles[slug] + (' · Bediz' if slug else '')
    url = ORIGIN + ('/'+slug if slug else '') + '/'
    extra_css = (f'<link rel="stylesheet" href="{asset_url("showcase.css")}">' if slug in ('', 'features') else '')
    html = f'''<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title><meta name="description" content="{description}">
<link rel="canonical" href="{url}"><link rel="icon" href="/assets/bediz.png">
<meta property="og:title" content="{title}"><meta property="og:description" content="{description}">
<meta property="og:type" content="website"><meta property="og:url" content="{url}"><meta property="og:image" content="{ORIGIN}/assets/marked.webp">
<link rel="stylesheet" href="{asset_url('style.css')}">{extra_css}<script src="{asset_url('site.js')}" defer></script></head>
<body><a href="#main" class="skip">Skip to content</a>
<header><div class="wrap bar">{logo}<button hidden class="menu" aria-label="Menu" aria-controls="nav" aria-expanded="false">{icon("menu")}</button><nav id="nav">{links}</nav></div></header>
<main class="wrap" id="main">{body}</main>
<footer><div class="wrap"><div>{logo}<a class="projects" href="https://gokcol.online/">Explore more projects by Orhan Gökçöl ↗</a></div>
<div><a href="/features/">Features</a><a href="/features/#scroll">Panorama</a><a href="/features/#video">Video editing</a><a href="/library/">Library</a><a href="/annotations/">Annotations</a><a href="/download/">Download</a><a href="/releases/">What’s new</a></div>
<div><a href="/help/">Learn Bediz</a><a href="/help/#touch">Touch controls</a><a href="/support/">Support</a><a href="/privacy/">Privacy</a></div>
<div><a href="{GH}">GitHub ↗</a><a href="{STORE}">Microsoft Store ↗</a><a href="mailto:{EMAIL}">Email the developer</a></div>
</div></footer></body></html>'''
    (folder / ('404.html' if slug=='404' else 'index.html')).write_text(html)


def lessons_row():
    return ''.join(f'''<a class="lesson" href="/help/#{item['slug']}"><div>
    {shot(item["cover"],"")}<b>{icon("play")}</b><small>0:{len(item["steps"])*4:02d}</small></div>
    <h3>{item['title']}</h3></a>''' for item in lessons[:4])


def strip():
    return f'''<section class="cta"><div><h2>Ready for your first capture?</h2>
    <p>Free on macOS and Windows. No account required.</p></div>{cta()}</section>'''


hero = f'''<section class="hero"><div><a class="release" href="/releases/"><i></i> Bediz 6.1 <span>What’s new ↗</span></a>
<h1>Capture it.<br><em>Make it clear.</em></h1>
<p>Capture a scrolling spreadsheet, point out a detail or record four windows in one video. Your projects stay on your computer.</p>
<div class="actions">{cta()}<a class="watch" href="/help/#first-capture">{icon("play")} Watch a lesson</a></div>
<small>Free for Mac and Windows &nbsp; · &nbsp; No sign-up</small></div>
{previews.editor(icon, shot)}</section>'''
shortcuts = [
    ('capture', 'Capture', 'Regions & scroll', '/features/#capture'),
    ('mark', 'Annotate', 'Arrows & callouts', '/annotations/'),
    ('edit', 'Edit', 'Cutouts & privacy', '/features/#edit'),
    ('record', 'Record', 'Video & audio', '/features/#record'),
    ('album', 'Guides', 'Steps & albums', '/features/#album'),
    ('library', 'Library', 'Search & organize', '/library/'),
]
tiles = ''.join(f'<a href="{href}"><b>{icon(key)}</b><strong>{label}</strong><span>{escape(desc)}</span></a>'
                for key, label, desc, href in shortcuts)
page('', hero + f'''<section class="tiles" aria-label="Explore Bediz">{tiles}</section>
<section class="highlights"><div class="sectiontitle"><div><span class="tag">Try the previews</span>
<h2>See what Bediz can do.</h2></div>{link("/features/", "Explore all features")}</div>
{previews.recording(icon, link)}
<div class="sample-pair">{previews.panorama(icon, link)}{previews.album(icon, link)}</div>
<div class="quick-guides">
<a href="/help/#ocr">{icon("ocr")}<strong>Copy text from a screenshot</strong><p>Grab a reference number or a line from a scanned page.</p></a>
<a href="/help/#background">{icon("cutout")}<strong>Remove a background</strong><p>Isolate a logo and keep the edges transparent in a PNG.</p></a>
<a href="/help/#video-edit">{icon("film")}<strong>Add timed video annotations</strong><p>Show an arrow just long enough to point out a button.</p></a>
</div>
</section>
<section class="learn"><div class="sectiontitle"><div><span class="tag">Learn by watching</span><h2>One task at a time.</h2></div>{link("/help/","All tutorials")}</div>
<div class="lessons">{lessons_row()}</div></section>
<section class="touch-link"><div><h2>Using a touchscreen?</h2><p>Draw with a fingertip or spread two fingers to enlarge your thumbnails.</p></div>{link("/help/#touch","See touch controls")}</section>''' + strip(),
     'Free screenshots and screen recording for Mac and Windows. Add annotations, capture scrolling pages, record multiple windows and create illustrated guides.')
page('features', features.directory(icon, link) + strip(),
     'Find Bediz tools for Panorama, OCR, background removal, timed annotations, screen recording, video editing, Step Recorder, Smart Albums and more.')
page('library', intro('Library','Find the shot you remember.', 'Browse by day, narrow the results or collect related projects in an album. Choose a view to explore the sample Library. Tap the screenshot to enlarge it.')+guides.library+strip(),
     'See Library views, filter screenshots, find duplicates, compare albums and Smart Albums, and review local storage in Bediz.')
page('annotations', intro('Annotations','One chart, four ways to explain it.', 'Choose a tool below to compare the results on the same screenshot. Choose Original to see what changed, or tap the image for a closer look.')+guides.annotations+strip(),
     'Compare arrows, outlines, callouts, numbered steps and blur. Learn how to draw, format text and export a flattened copy in Bediz.')
page('download',intro(f'Version {RELEASE} · Build {BUILD}','Download Bediz.','Free to use on your own computer. Pick the version that fits your device.')+f'''
<section class="pair"><article><span class="tag">Apple silicon</span><h2>Mac</h2><p>macOS 14 or newer · M-series chips</p>
<a class="btn" href="{URL}macos-arm64.dmg">{icon("download")} Download DMG</a>
<p>Open the notarized disk image and drag Bediz into Applications. Allow screen recording when macOS asks.</p>
<a href="{URL}macos-arm64.zip">Mac ZIP</a> · <a href="{URL}macos-arm64.dmg.sha256">DMG checksum</a></article>
<article><span class="tag">Windows x64</span><h2>Windows</h2><p>Choose the Store or a direct download.</p>
<a class="btn" href="{STORE}">{icon("download")} Microsoft Store</a>
<p>Store updates arrive through Microsoft. For a standalone installation, use the setup file or extract the portable ZIP.</p>
<a href="{URL}Setup.exe">Setup EXE</a> · <a href="{URL}windows-x64.zip">Portable ZIP</a> · <a href="{URL}Setup.exe.sha256">EXE checksum</a></article></section>
<div class="plain"><p>Direct downloads come from <a href="{GH}/releases/tag/{TAG}">this GitHub release</a>. Store availability and version numbers can differ.</p>{link("/help/","Take your first capture")}</div>''',
     'Get Bediz for Apple silicon or Windows x64 from GitHub or the Microsoft Store.')

def answers(pairs):
    return ''.join(f'<details><summary>{question}</summary><p>{answer}</p></details>' for question,answer in pairs)


tips = [
 'To select just part of the window, choose Region and drag a rectangle instead. Press Esc to cancel the capture.',
 'Save the .myimage project if you want to edit the arrow later. Use a flattened PNG for sharing. Review any private details before sending it.',
 'Use Pause before entering personal information. Choose Done to open the album, then edit the titles and export your guide as a PDF.',
 'To return a project later, open the album, select an image and choose Move to Library. Check the destination and confirm.',
 'Use the magnifying glass to search words inside screenshots. The name filter searches filenames and times.',
 'Place your notes in empty space so they leave the original detail visible. Double-click a callout to edit its text.',
 'For sensitive information, use Solid cover in Find private details. Review all matches and cover missed details. The editable project keeps the original pixels.']
lessons_html = ''
for n,item in enumerate(lessons):
    slug=item['slug']
    steps=''.join(f'<li>{escape(step[-1])}</li>' for step in item['steps'])
    lessons_html+=f'''<section class="tutorial" id="{slug}"><div><span class="tag">Lesson 0{n+1} · {len(item["steps"])*4} seconds</span><h2>{item["title"]}</h2>
    <ol>{steps}</ol><p>{tips[n]}</p></div><video poster="/assets/{item["cover"]}.webp" preload="none" controls playsinline aria-label="{item["title"]}, silent video with written instructions" src="{asset_url(slug+'.mp4')}">Read the written steps alongside this video.</video></section>'''
links=''.join(f'<a href="#{item["slug"]}">{item["title"]}</a>' for item in lessons)
page('help',intro('Learn Bediz','Try it in under a minute.','Watch a short, silent tutorial or follow the steps beside it. The examples show Bediz 6.1 on Mac. Windows menus can differ.')+
     f'<div class="jump">{links}<a href="#touch">Touch controls</a><a href="#recording">Record video</a><a href="#video-edit">Edit a video</a><a href="#scroll">Scroll capture</a><a href="#ocr">Copy text</a><a href="#background">Remove a background</a></div>'+lessons_html+guides.touch+'''
<section class="prose" id="recording"><span class="tag">More guides</span><h2>Record more than one window</h2>
<ol><li>Open Record video from Home. Choose 2–4 windows in Recording options.</li>
<li>Choose a frame rate, resolution and sound source. Leave audio off for a silent recording.</li>
<li>Choose Capture Now. Select the windows, check each preview and adjust the framing before recording.</li>
<li>Stop the recording, play it back and mark the range you want to share. Choose Export video on Mac or Export MP4 on Windows to save a copy.</li></ol>
<h2 id="video-edit">Turn a recording into a short answer</h2>
<ol><li>Open your recording. Pause at the first frame you need and mark the start. Move to the last frame you want and mark the end.</li>
<li>To point out a detail, pause on it and choose <strong>Annotate This Frame</strong>. Draw an arrow or add a label, set Duration and choose Send to Video.</li>
<li>Play through the section to check that the note appears at the right time. Use Save Video Project to keep editing later. Keep the source recordings alongside it.</li>
<li>Open the Range actions and choose <strong>Export marked range</strong> to share a separate MP4 of just this section.</li></ol>
<h2 id="scroll">Capture a scrolling spreadsheet</h2>
<ol><li>Choose Region, drag a rectangle around the sheet, then open Scroll Capture.</li>
<li>Choose a single direction for a long list or Panorama for a table that extends across and down. Mark any fixed headers or edges that should appear only once.</li>
<li>Start with Balanced speed. In Manual, scroll in short steps with plenty of overlap. In Panorama, set the right edge once the last column is visible, then follow the next direction.</li>
<li>Check the preview before finishing. Review joins can trim repeated rows or columns. If a row is missing, recapture with smaller steps.</li></ol>
<h2 id="ocr">Copy text from a screenshot</h2>
<ol><li>For a number or phrase on screen, open Capture, choose <strong>Text</strong> and click Capture Now. Draw around the lines you need and choose Copy text.</li>
<li>For a picture you already have, open it in Editor. Drag a rectangle with Select and choose <strong>Extract text</strong>. Leave the image unselected to read the whole picture.</li>
<li>Check names, punctuation and digits, then copy the words you want. Recognition runs locally. On Windows, the available languages depend on your installed language packs.</li></ol>
<h2 id="background">Remove a background</h2>
<ol><li>Open a logo or photo in Editor. To work on just part of the picture, select that area first.</li>
<li>Choose <strong>Fill → Match edges</strong> to remove the background color connected to the border. Adjust Tolerance and choose Match edges again if an outline remains. On Mac, use Keep subject to separate a subject from a busy photo.</li>
<li>Check the edges at full size. Save the editable project, then choose File → Save As and select PNG to keep the transparent areas.</li></ol>
<h2>Find more inside Bediz</h2><p>Press <kbd>F1</kbd> or choose Help &amp; tutorials in the Calico menu. To search commands, press <kbd>⌘ K</kbd> on Mac or <kbd>Ctrl K</kbd> on Windows.</p>
</section>'''+strip(), 'Short Bediz lessons for screenshots, arrows, step-by-step guides, albums, screen recording and scrolling capture.')
page('support',intro('Support','How can we help?', 'Start with the most common questions or send a note directly to the developer.')+'''
<section class="prose faq">'''+answers([
('How do I change the capture shortcut?', 'Open Capture Now and click the current shortcut. Pick a combination that another app is not using. You can always start a capture from Home.'),
('Why can’t I capture my screen on Mac?', 'Check the screen recording permission for Bediz in System Settings → Privacy &amp; Security. Quit and reopen Bediz if macOS asks. Automatic scrolling may need additional permission.'),
('Can I use a touchscreen?', 'On compatible devices, tap the toolbar, draw with a finger or pen and pinch to resize the thumbnail grid. <a href="/help/#touch">See the touch guide</a> for larger controls and alternatives.'),
('Where did my screenshot go?', 'Check the destination on the Capture screen. A project can go to the Library or an album. A clipboard-only capture is available to paste. If you chose a different Library folder, open that folder from Capture.'),
('Can I get a deleted image back?', 'Try Undo right away. During the same session, check Recently deleted in Library. After quitting, look in the system Trash or Recycle Bin.'),
('How do I export a video?', 'Open a recording. Use Export video on Mac or Export MP4 on Windows for the whole timeline or mark a range and export that section. Check the saved video before removing the original.'),
('How do I check for an update?', 'Open the Calico menu and choose Check for Updates. For a Store installation, check the corresponding Store. About Bediz shows the version and build number.')])+f'''</section>
<section class="pair"><article><h2>Send a message</h2><p>Include the operating system, the build number from About Bediz, and what happened. Leave personal data out of attachments.</p>
{link("mailto:"+EMAIL,EMAIL)}</article><article><h2>Report an issue</h2><p>GitHub issues are public. Use a sample image and remove names, private links and file paths.</p>{link(GH+"/issues","Open GitHub issues")}</article></section>''','Help with shortcuts, screen capture permissions, project storage, video export and feedback.')
page('releases',intro('Release notes','What’s new in Bediz','Check About Bediz for your version and build number.')+f'''
<section class="prose releases"><span class="tag">Build {BUILD}</span><h2>Bediz {RELEASE}</h2>
<p>Keep the albums you use most within reach, and find a tool or tutorial without leaving your work.</p>
<ul><li>Choose <strong>Show in capture list</strong> in each album. The ten-album limit is gone.</li>
<li>Move projects from Library or Recents. Double-click a cover to review the move, then confirm or go back.</li>
<li>Search commands and tutorials together with ⌘ K on Mac or Ctrl K on Windows. Use F1 for help with the current screen.</li>
<li>Open Quick start to take a screenshot, set up a recording or create a canvas.</li>
<li>Automatic scrolling gives slow pages more time to settle after they start moving.</li></ul>
{link(GH+"/releases/tag/"+TAG,"Downloads and checksums for build 288")}
<hr><span class="tag">31 December 2026 · Build 287</span><h2>Bediz 6.0.0</h2>
<p>Large images open faster on Apple silicon. The Windows application takes up slightly less disk space. This maintenance update keeps the same project format.</p>{link(GH+"/releases/tag/v6.0.0-build287","Downloads and checksums for build 287")}
<hr><span class="tag">Bediz 6.0 · Build 286</span><h2>Organize and edit a whole project</h2>
<ul><li>Filter your library with saved Smart Album rules. Review large files in Storage and restore recent deletions during the current session.</li>
<li>Remove a background with Match edges. On Mac, Keep subject can isolate a person or object in a photo.</li>
<li>Add Step Recorder screenshots manually or wait for the screen to settle after a click.</li>
<li>Review joins in a scrolling capture. Trim repeated rows and columns.</li>
<li>Mark and export a section of your video without changing the original.</li></ul>{link(GH+"/releases","Browse all releases")}</section>'''+strip(),
     'Bediz release notes and links to the published downloads and checksums.')
policy = (ROOT.parent/'PRIVACY.md').read_text().split('\n',1)[1]
def format_block(block):
    text=escape(' '.join(block.splitlines()))
    if text.startswith('## '):
        return '<h2>'+text[3:]+'</h2>'
    text=text.replace(f'[{EMAIL}](mailto:{EMAIL})',f'<a href="mailto:{EMAIL}">{EMAIL}</a>')
    return '<p>'+re.sub(r'`([^`]+)`',r'<code>\1</code>',text)+'</p>'

page('privacy',intro('Privacy','Bediz privacy policy','Read how Bediz handles screen content, recordings, projects and app updates.')+
     '<article class="prose">'+''.join(format_block(p.strip()) for p in policy.split('\n\n') if p.strip())+
     '<h2>This website</h2><p>Pages, images and lessons are served directly from this site. There are no advertising trackers or analytics cookies. The web server can log connection details such as IP addresses, requested paths and times. GitHub and Microsoft handle downloads under their own policies.</p></article>',
     'Read the Bediz privacy policy for screen captures, local files, audio, device permissions and update checks.')
page('404',intro('404','Page not found.','Check the address or start from the Bediz home page.')+link('/','Go home'),'This page is unavailable.')
(OUT/'robots.txt').write_text('User-agent: *\nAllow: /\nSitemap: '+ORIGIN+'/sitemap.xml\n')
(OUT/'sitemap.xml').write_text('<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">'+''.join('<url><loc>'+ORIGIN+'/'+(s+'/' if s else '')+'</loc></url>' for s in titles if s!='404')+'</urlset>')
assets = {'bediz.png', 'site.js', 'style.css', 'showcase.css'}
for file in OUT.rglob('*.html'):
    assets.update(re.findall(r'/assets/([a-zA-Z0-9.-]+)', file.read_text()))
(OUT/'assets').mkdir(exist_ok=True)
for file in sorted(assets):
    shutil.copyfile(ROOT/'assets'/file, OUT/'assets'/file)

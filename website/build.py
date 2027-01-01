"""Build the public site from approved release information only."""
import json
from hashlib import sha256
import re
import shutil
from html import escape
from pathlib import Path

import guides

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
    html = f'''<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title><meta name="description" content="{description}">
<link rel="canonical" href="{url}"><link rel="icon" href="/assets/bediz.png">
<meta property="og:title" content="{title}"><meta property="og:description" content="{description}">
<meta property="og:type" content="website"><meta property="og:url" content="{url}"><meta property="og:image" content="{ORIGIN}/assets/marked.webp">
<link rel="stylesheet" href="{asset_url('style.css')}"><script src="{asset_url('site.js')}" defer></script></head>
<body><a href="#main" class="skip">Skip to content</a>
<header><div class="wrap bar">{logo}<button hidden class="menu" aria-label="Menu" aria-controls="nav" aria-expanded="false">{icon("menu")}</button><nav id="nav">{links}</nav></div></header>
<main class="wrap" id="main">{body}</main>
<footer><div class="wrap"><div>{logo}<a class="projects" href="https://gokcol.online/">Explore more projects by Orhan Gökçöl ↗</a></div>
<div><a href="/features/">Features</a><a href="/library/">Library</a><a href="/annotations/">Annotations</a><a href="/download/">Download</a><a href="/releases/">What’s new</a></div>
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


features = [
 ('capture','Capture','Fit the whole page in one shot.',
  'Select a window or draw a region. For a long page, scroll vertically or horizontally. In a wide spreadsheet, use Panorama and mark fixed edges to keep the headers once.',
  'capture','Capture options with Region selected','first-capture'),
 ('mark','Annotate','Point to the detail that matters.',
  'Draw an arrow, highlight a value or add a numbered step. Blur sensitive details and check the result before sharing. Save an editable project and send a flattened copy.',
  'marked','A red arrow and outline call attention to the Friday column','mark-up'),
 ('record','Record','Show up to four windows together.',
  'Record an app, a display or multiple windows. Choose the frame rate and sound source. Mark a range to export a shorter clip, or annotate a paused frame.',
  'video','Recording options for a window, multiple windows or a full display','recording'),
 ('album','Organize','Turn a sequence into a guide.',
  'Use Step Recorder to save a screenshot for each click, or add steps manually. Edit the captions in an album, rearrange the sequence and export a PDF.',
  'steps','Step Recorder with On click and Manual controls','steps'),
 ('library','Library','Look up words inside a screenshot.',
  'Search text in stored images and projects. Save Smart Album rules to collect matches by date, name or file type. Check Storage for large files and review possible duplicates.',
  'gallery','Ten Library projects grouped into two days','find')]

hero = f'''<section class="hero"><div><a class="release" href="/releases/"><i></i> Bediz 6.1 <span>What’s new ↗</span></a>
<h1>Capture it.<br><em>Make it clear.</em></h1>
<p>Take screenshots, mark up the details and record up to four windows together. Keep every project on your computer.</p>
<div class="actions">{cta()}<a class="watch" href="/help/#first-capture">{icon("play")} Watch a lesson</a></div>
<small>Free for Mac and Windows &nbsp; · &nbsp; No sign-up</small></div>
<div class="stage"><div class="selection"><i></i><i></i><i></i><i></i>
<div class="screen">{shot("marked",features[1][5],True)}</div></div>
<span class="float">{icon("mark")} Editable annotations</span>
<svg viewBox="0 0 110 68" class="curl" fill="none" aria-hidden="true"><path d="M7 8C25 61 93 10 58 17C35 22 57 70 100 47M83 41L102 46L94 62" stroke="currentColor" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/></svg>
</div></section>'''
destinations = {'mark':'/annotations/', 'library':'/library/'}
tiles = ''.join(f'<a href="{destinations.get(key, "/features/#"+key)}"><b>{icon(key)}</b><strong>{label}</strong><span>{desc}</span></a>'
                for (key,label,*_),desc in zip(features,('Region, window or scroll','Arrows, text and blur','Video with audio','Albums and guides','Find saved captures')))
page('', hero + f'''<section class="tiles">{tiles}</section>
<section class="learn"><div class="sectiontitle"><div><span class="tag">Learn by watching</span><h2>One task at a time.</h2></div>{link("/help/","All tutorials")}</div>
<div class="lessons">{lessons_row()}</div></section>
<section class="split"><div class="shot">{shot("video",features[2][5])}</div><div><span class="tag">Screen recorder</span>
<h2>Show both sides of the story.</h2><p>Keep a demo and its result in the same video. Pick the windows you want to show and leave the rest of your desktop out of the recording.</p>
{link("/features/#record","Explore recording")}</div></section>
<section class="touch-link"><div><h2>Using a touchscreen?</h2><p>Draw with a fingertip or spread two fingers to enlarge your thumbnails.</p></div>{link("/help/#touch","See touch controls")}</section>''' + strip(),
     'Free screenshots and screen recording for Mac and Windows. Add annotations, capture scrolling pages, record multiple windows and create illustrated guides.')
blocks = ''
for i,(key,label,title,copy,img,alt,lesson) in enumerate(features):
    blocks+=f'''<section class="split feature" id="{key if i<4 else "find"}">
    <div class="shot">{shot(img,alt,i==0)}</div><div><span class="tag">{label}</span><h2>{title}</h2><p>{copy}</p>{link(destinations.get(key, "/help/#"+lesson), {"mark":"Compare annotation tools","library":"Tour the Library"}.get(key,"See how it works"))}</div></section>'''
page('features',intro('Features','From screenshot to walkthrough.','Choose just the part of the screen you need. Keep a project editable and share an image, PDF or video.')+blocks+strip(),
     'Explore scrolling capture, annotation tools, multi-window recording, Smart Albums and Step Recorder in Bediz.')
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
     f'<div class="jump">{links}<a href="#touch">Touch controls</a><a href="#recording">Record video</a><a href="#scroll">Scroll capture</a></div>'+lessons_html+guides.touch+'''
<section class="prose" id="recording"><span class="tag">More guides</span><h2>Record more than one window</h2>
<ol><li>Open Record video from Home. Choose 2–4 windows in Recording options.</li>
<li>Choose a frame rate, resolution and sound source. Leave audio off for a silent recording.</li>
<li>Choose Capture Now. Select the windows, check each preview and adjust the framing before recording.</li>
<li>Stop the recording, play it back and mark the range you want to share. Choose Export MP4 to save a copy.</li></ol>
<h2 id="scroll">Capture a scrolling spreadsheet</h2>
<ol><li>Choose Region, drag a rectangle around the sheet, then open Scroll Capture.</li>
<li>Choose a single direction for a long list or Panorama for a table that extends across and down. Mark any fixed headers or edges that should appear only once.</li>
<li>Start with Balanced speed. In Manual, scroll in short steps with plenty of overlap. In Panorama, set the right edge once the last column is visible, then follow the next direction.</li>
<li>Check the preview before finishing. Review joins can trim repeated rows or columns. If a row is missing, recapture with smaller steps.</li></ol>
<h2>Find more inside Bediz</h2><p>Press <kbd>F1</kbd> or choose Help &amp; tutorials in the Calico menu. To search commands, press <kbd>⌘ K</kbd> on Mac or <kbd>Ctrl K</kbd> on Windows.</p>
</section>'''+strip(), 'Short Bediz lessons for screenshots, arrows, step-by-step guides, albums, screen recording and scrolling capture.')
page('support',intro('Support','How can we help?', 'Start with the most common questions or send a note directly to the developer.')+'''
<section class="prose faq">'''+answers([
('How do I change the capture shortcut?', 'Open Capture Now and click the current shortcut. Pick a combination that another app is not using. You can always start a capture from Home.'),
('Why can’t I capture my screen on Mac?', 'Check the screen recording permission for Bediz in System Settings → Privacy &amp; Security. Quit and reopen Bediz if macOS asks. Automatic scrolling may need additional permission.'),
('Can I use a touchscreen?', 'On compatible devices, tap the toolbar, draw with a finger or pen and pinch to resize the thumbnail grid. <a href="/help/#touch">See the touch guide</a> for larger controls and alternatives.'),
('Where did my screenshot go?', 'Check the destination on the Capture screen. A project can go to the Library or an album. A clipboard-only capture is available to paste. If you chose a different Library folder, open that folder from Capture.'),
('Can I get a deleted image back?', 'Try Undo right away. During the same session, check Recently deleted in Library. After quitting, look in the system Trash or Recycle Bin.'),
('How do I export a video?', 'Open a recording. Use Export MP4 for the whole timeline or mark a range and export that section. Check the saved video before removing the original.'),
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
assets = {'bediz.png', 'site.js', 'style.css'}
for file in OUT.rglob('*.html'):
    assets.update(re.findall(r'/assets/([a-zA-Z0-9.-]+)', file.read_text()))
(OUT/'assets').mkdir(exist_ok=True)
for file in sorted(assets):
    shutil.copyfile(ROOT/'assets'/file, OUT/'assets'/file)

"""Public feature index. Keep existing anchors stable for links to the 6.1 site."""
from dataclasses import dataclass
from html import escape


@dataclass(frozen=True)
class Group:
    key: str
    title: str
    icon: str
    image: str
    alt: str
    link: str
    action: str
    tools: tuple[tuple[str, str], ...]


groups = (
    Group('capture', 'Screen capture', 'capture', 'capture', 'Region capture settings and timer',
          '/help/#first-capture', 'Take a screenshot', (
        ('Region, window or display', 'Frame a detail with the 4× magnifier, isolate a window or capture an entire display. Set a timer to give yourself time to open a menu.'),
        ('Shaped screenshots', 'Start with a rectangle. Choose Ellipse for a portrait, hold Shift as you resize for a circle, or trace an outline with Lasso.'),
        ('Four corners', 'Fit the corners to an angled slide. Keep the original angle or choose Auto-straighten and pick a top edge. Save as PNG for transparent margins.'),
        ('Multi-region capture', 'Select several parts of one display. Keep a chart and its legend in their original positions with a transparent gap between them.'),
        ('Copy text with OCR', 'Choose Text to copy words you can’t select on screen. For a saved image, use Extract text in Editor. Check the result before pasting it.'),
    )),
    Group('scroll', 'Scrolling & Panorama', 'pan', 'window', 'Window selection in Capture',
          '/help/#scroll', 'Capture a spreadsheet', (
        ('Vertical or horizontal', 'Scroll down a long receipt, across a timeline or through a PDF. Start with a window or a rectangular region.'),
        ('Panorama', 'For a sheet that extends both ways, start at the upper left. Set the right edge at the last column, then finish at the last row.'),
        ('Frozen rows and columns', 'In a rectangular region, mark the cells that move. In Panorama, check all four shaded edges so each fixed header appears once.'),
        ('Automatic or manual', 'Let Auto move the view, pause to check the preview or switch to Manual. When scrolling yourself, leave about half the last view visible.'),
        ('Review joins', 'Inspect the seams before saving. Trim a repeated strip of rows or columns, then undo and retry if necessary. Recapture missing content with smaller steps.'),
    )),
    Group('mark', 'Annotations', 'mark', 'callout', 'A callout explains a peak on a weekly chart',
          '/annotations/', 'Compare the tools', (
        ('Arrows and callouts', 'Bend an arrow with its handles or rotate it to point at a control. Move a callout tip while keeping the label in clear space.'),
        ('Rich text and numbered steps', 'Change the font, weight or color of selected words within a label. Place numbered markers in order to show where to click.'),
        ('Shapes and fills', 'Give the outline and fill separate colors and opacity. Mix up to four colors in a gradient, add a texture or tilt and turn a 3D shape.'),
        ('Pen, highlighter and spotlight', 'Circle a detail freehand, highlight a line or dim the area around a control. Magnify brings a small label into focus.'),
        ('Editable layers and presets', 'Align, distribute, group or lock objects. Save a group as a preset to insert an editable copy in the next screenshot.'),
    )),
    Group('edit', 'Image editing & privacy', 'edit', 'blur', 'A private value hidden in a sample dashboard',
          '/help/#blur', 'Watch the privacy lesson', (
        ('Find private details', 'Scan for faces and sensitive text in a selection or the image. Check for misses, use Solid cover for secrets and inspect a flattened copy before sharing.'),
        ('Background removal', 'Use Fill → Match edges to clear a solid background. Adjust tolerance and export a transparent PNG. On Mac, Keep subject can isolate a person or object in a photo.'),
        ('Select and rotate', 'Draw a rectangle, ellipse, lasso or polygon. Rotate a selection or the whole canvas by hand, or align a slanted edge horizontally or vertically.'),
        ('Combine screenshots', 'Drag another project from Recents onto your canvas as an image layer. Turn on automatic canvas expansion to make room for it.'),
        ('Finishing and export', 'Crop, resize or flip the image, then add a border or shadow in Quick Effects. Keep an editable .myimage project and share a PNG, JPEG or PDF.'),
    )),
    Group('record', 'Screen recording', 'record', 'video', 'Bediz video recording settings',
          '/help/#recording', 'Set up a recording', (
        ('Up to four windows', 'Choose a single app, a full display or two to four window previews. Record a demonstration and its result together in one MP4.'),
        ('Individual framing', 'Arrange the windows side by side, stacked or in a grid. Adjust framing, detail and pointer visibility for each window.'),
        ('Picture and sound', 'Record system audio, narrate through the microphone or stay silent. Choose a frame rate, including 120 fps where supported, or enter a custom rate.'),
        ('Countdown and duration', 'Set a countdown and a recording limit. Check the estimated file size against available space before a long session.'),
        ('Presenter camera · Mac', 'Place a camera bubble in a corner or position it freely. Check the live preview, adjust the size and mirror the camera if you prefer.'),
    )),
    Group('video', 'Video editing', 'film', 'marked', 'Arrow and outline tools available when annotating a frame',
          '/help/#video-edit', 'Edit a recording', (
        ('Timed annotations', 'Pause on the right frame, add arrows or text with Annotate This Frame and choose how long the artwork stays visible. Reopen it to make a change.'),
        ('Trim, split and export', 'Cut a pause out of the timeline or mark a range to export just the answer to a question. The original recording stays intact.'),
        ('Editable video projects', 'Save the timeline and overlays in a .bedizvideo file. Keep the source clips available for later edits and send an MP4 for playback.'),
        ('Pages and freeze frames · Mac', 'Add a title page, hold a frame for a closer look or reorder clips. Set transitions and audio fades before exporting.'),
        ('Auto Subtitles · macOS 26+', 'Generate captions on your device after downloading a supported speech model. Review the timing, copy the transcript or save an SRT file.'),
    )),
    Group('album', 'Albums & Step Recorder', 'album', 'steps', 'Step Recorder with automatic and manual options',
          '/help/#steps', 'Make a walkthrough', (
        ('Step Recorder', 'Capture a full screen on each click or add steps manually. Set a delay for menus to settle. Pause before entering private information.'),
        ('Illustrated PDF guides', 'Edit step titles and captions, reorder the pictures and export a guide. Use numbered marks to show the next action.'),
        ('Five album templates', 'Choose Walkthrough, Contact sheet, Field notes, Comparison or Storyboard. Preview the page layout before you start.'),
        ('Capture straight into an album', 'Enable Show in capture list for as many albums as you like. Pick one destination per capture and switch it off when the project ends.'),
        ('Move projects in batches', 'Select projects in Library or Recents and choose Move to Album. Review the destination before confirming. Move images back to Library when needed.'),
    )),
    Group('find', 'Library & search', 'library', 'gallery', 'Sample images grouped by day in the Library',
          '/library/', 'Tour the Library', (
        ('Search inside images', 'Remember a phrase but forgot the filename? Search screenshots in Library or Albums with on-device text recognition (OCR). Check highlighted matches in a list or grid.'),
        ('Smart Albums', 'Combine rules for dates, names, file types or favorites. A collection of recent videos updates as you work and leaves the files in place.'),
        ('Compare duplicates', 'Review matching and similar images side by side before deleting either one. Identical pixels can hide different editable layers.'),
        ('Storage and recovery', 'Review large files by category. Undo a deletion or open Recently deleted during the same session. After quitting, check Trash or Recycle Bin.'),
        ('Quick Peek and selection', 'Hold Space in Recents to inspect a capture. Use Shift with the arrow keys to select a range, or filter by type and date in Library.'),
    )),
    Group('workspace', 'Workspace & shortcuts', 'tune', 'editor', 'Editor with a vertical tool dock and the Properties panel',
          '/help/#touch', 'See touch controls', (
        ('Command search', 'Press ⌘ K on Mac or Ctrl K on Windows to find a command or tutorial. Press F1 for help with the screen in front of you.'),
        ('Capture from any app', 'Pick a global capture shortcut or use Capture Now in the Mac menu bar or Windows system tray. Choose Editor, Clipboard or a ready album.'),
        ('Custom toolbars', 'Switch between Magnetic Dock, Floating Dock, Focus Dock and Classic. Pin favorite tools and dock or float the Properties panel.'),
        ('Touch, pen and trackpad', 'Tap a tool, draw freehand or pinch to resize thumbnails in Library and Albums on compatible devices. Increase interface size in Settings.'),
        ('A personal workspace', 'Choose a workspace style and arrange Library by day. Adjust thumbnail size, save favorite tool styles and assign single-letter shortcuts.'),
    )),
)


def directory(icon, link):
    count = sum(len(group.tools) for group in groups)
    menu, panels = [], []
    for g in groups:
        title = escape(g.title)
        menu.append(f'<a href="#{g.key}">{icon(g.icon)}{title}</a>')
        items = ''.join(f'<li><h3>{escape(name)}</h3><p>{escape(body)}</p></li>'
                        for name, body in g.tools)
        panels.append(f'''<section id="{g.key}" class="family">
          <div class="family-head"><h2>{title}</h2>{link(g.link, g.action)}</div>
          <ul><li class="sample"><a class="example" href="/assets/{g.image}.webp" target="_blank" rel="noopener"
             aria-label="Open full-size example in a new tab. {escape(g.alt)}">
          <img src="/assets/{g.image}.webp" width="1664" height="1040" alt="{escape(g.alt)}" loading="lazy"></a></li>{items}</ul>
        </section>''')
    return f'''<section class="finder-intro"><span class="tag">Bediz features</span>
    <h1>What would you like to do?</h1>
    <p>Explore {count} tools and techniques for screenshots, video and illustrated guides.</p>
    <div class="finder" hidden>
      <label>{icon("search")}<input type="search" placeholder="Search features" aria-label="Search features" autocomplete="off"></label>
      <div class="queries">Try <button>Panorama</button><button>OCR</button><button>Subtitles</button><button>PDF</button></div>
    </div></section>
    <div class="catalog"><aside aria-label="Feature categories">{''.join(menu)}</aside>
    <div class="results"><div class="matches" hidden><strong role="status"></strong><button>Show all features</button></div>
    {''.join(panels)}</div></div>'''

"""Product tours. Each example uses a demonstration project rendered by Bediz."""
from html import escape


def tour(label, scenes):
    """Keep each example available as an image and text when scripts are disabled."""
    controls = []
    figures = []
    for i, (name, caption, title, alt, body) in enumerate(scenes):
        controls.append(f'<button type="button" aria-pressed="{"true" if i == 0 else "false"}" aria-controls="scene-{name}">{caption}</button>')
        figures.append(f'''<figure id="scene-{name}">
        <a class="example" href="/assets/{name}.webp" target="_blank" rel="noopener" aria-label="Open full-size image in a new tab. {escape(alt)}"><img src="/assets/{name}.webp" width="1664" height="1040" alt="{escape(alt)}"></a>
        <figcaption><h2>{title}</h2><p>{body}</p></figcaption></figure>''')
    return f'''<section class="tour" aria-label="{label}">
    <div class="switcher" role="group" aria-label="Choose an example" hidden>{''.join(controls)}</div>
    <div aria-live="polite" aria-atomic="true">{''.join(figures)}</div></section>'''


library = tour('Explore the Library', [
    ('gallery', 'All files', 'Browse by day',
     'A gallery of ten sample projects grouped into Today and Yesterday',
     'Choose Images, Videos or Step Captures in Collections. Pick a date to narrow the view. Drag the thumbnail slider or pinch on the grid to see more files at once.'),
    ('filtered', 'Filter', 'From ten projects to four',
     'The word Weekly in the name filter leaves four matching projects',
     'Here we typed <strong>Weekly</strong> into the name or time filter. Clear the field to bring everything back. If the word is inside the screenshot, use the magnifying glass instead.'),
    ('albums', 'Albums', 'Keep a project together',
     'Three album covers with sample project thumbnails and titles',
     'Open Albums to create a home for a project. Enable <strong>Show in capture list</strong> and choose that album as the capture destination. Pause it when the task is done.'),
    ('storage', 'Storage', 'See what takes up space',
     'The Storage dialog shows sizes for each category and lists the largest files',
     'Choose <strong>Storage</strong> to see the size of each category. Reveal a large item in its folder to check it before deciding whether to keep it.'),
]) + '''
<section class="pair"><article><span class="tag">Smart albums</span><h2>Collect by a rule.</h2>
<p>Try a collection for screenshots from the past week with “Weekly” in the filename. Open Smart albums, set the file type, name and date range, then choose Save and view. Matching projects appear automatically and stay in their original folders.</p>
<a href="/help/#find">Watch the Library lesson →</a></article>
<article><span class="tag">Albums</span><h2>Collect by hand.</h2>
<p>Select the projects you want to keep together, then choose Move to Album. Pick a cover or create an album. Review the move before confirming. Bediz puts the standalone files in Trash and keeps editable copies in the album.</p>
<a href="/help/#albums">Watch a project move →</a></article></section>
<section class="prose faq"><h2>When you need to…</h2>
<details><summary>Find a word inside a screenshot</summary><p>Open the magnifying glass in Library, enter a word you remember and choose Search. Bediz reads text locally and highlights matches. Try a larger word if the lettering was small.</p></details>
<details><summary>Check for duplicate images</summary><p>Choose Find duplicates, then Compare. Check both versions and their editable annotations before deleting anything. Two images can look the same while their projects differ.</p></details>
<details><summary>Select a range or move images back</summary><p>Choose the first thumbnail and hold Shift while using the arrow keys. In an album, use Move to Library and review the confirmation. For a touchscreen, use the checkboxes on the thumbnails.</p></details>
<details><summary>Recover a deleted project</summary><p>Choose Undo right away or open Library → Recently deleted during the same session. After you quit Bediz, look in the system Trash or Recycle Bin.</p></details>
</section>'''


annotations = tour('Compare annotation tools', [
    ('marked', 'Arrow & box', 'Draw attention to Friday',
     'An editable red arrow and rounded outline point to the tallest bar',
     'Drag an arrow toward the bar, then use Shapes to frame the column. Set the fill to transparent so the chart stays readable. Adjust the border color and width in Properties.'),
    ('callout', 'Callout', 'Explain the result',
     'A blue callout reading Friday leads points to the green bar',
     'Choose Callout, drag a bubble into open space and type a short note. Move the pointer tip separately to aim it without moving the text.'),
    ('numbered', 'Steps', 'Give the reader an order',
     'Three numbered circles mark the summary cards from left to right',
     'Choose Step from More tools. Tap or click each location in sequence. Change a number, its diameter or its colors in Properties. Moving a marker preserves its number.'),
    ('blur', 'Blur', 'Hide one value',
     'Blur covers the completed count while leaving its label visible',
     'Choose Blur and drag over the whole value. Adjust its strength in Properties. For sensitive data, use a solid cover and inspect the flattened export.'),
    ('editor', 'Original', 'Go back to the source',
     'The original weekly chart without any annotations',
     'Compare the original with each example above. Keep your <code>.myimage</code> project locally so you can change the artwork later. Export an image or PDF to share the result.'),
]) + '''
<section class="pair"><article><span class="tag">Text &amp; shapes</span><h2>Emphasize a few words.</h2>
<p>Double-click a text box or callout and select just the words to change. Adjust their color, size or emphasis. For shapes, set the outline and fill separately, then select Rotate shape in the floating toolbar to set the angle.</p>
<a href="/help/#callouts">Watch callouts and steps →</a></article>
<article><span class="tag">Freehand</span><h2>Sketch by hand.</h2>
<p>Choose Pen from More tools and circle a detail with your finger, pen or mouse. Use Eraser to tidy a stroke, or Highlighter to put a translucent band over a line of text.</p>
<a href="/help/#touch">Try the touch controls →</a></article></section>
<section class="prose faq"><h2>Finishing touches</h2>
<details><summary>Frame a detail without covering it</summary><p>Use Magnify to enlarge a small label or Spotlight to dim the surrounding image. An outlined shape with transparent fill keeps the original text easy to read.</p></details>
<details><summary>Reuse a style or an entire group</summary><p>Use the star to save a favorite tool style. To reuse a complete arrangement, select the objects and choose Presets → Save selection as preset. Each inserted copy can be edited separately.</p></details>
<details><summary>Reorder or move several annotations</summary><p>Open Layers to change the stacking order or lock a finished object. Select related annotations and group them to move them together. Use ⌘ Shift A on Mac or Ctrl Shift A on Windows to select all annotations.</p></details>
<details><summary>Check a capture for private details</summary><p>Choose Blur → Find private details. Review every suggestion and check for missed faces and text. A blur can leave details readable. Cover sensitive content fully, export a flattened image and inspect it at full size. The editable project still contains the original pixels.</p><a href="/help/#blur">Watch the blur lesson →</a></details>
</section>'''


touch = '''<section class="touch" id="touch"><span class="tag">Touchscreens &amp; trackpads</span>
<h2>Tap, draw and pinch.</h2>
<p>On a touchscreen, start with a tap on the toolbar. These controls work when your device passes touch or gesture input to Bediz.</p>
<div class="gestures">
<article><svg viewBox="0 0 100 64" aria-hidden="true"><circle cx="50" cy="32" r="27" opacity=".25"/><circle cx="50" cy="32" r="18"/><circle cx="50" cy="32" r="7" fill="currentColor"/></svg>
<h3>Tap a tool</h3><p>Tap Arrow, Text or another tool to start. Tap it again to return to Select. Open the three dots for More tools and Toolbar options.</p></article>
<article><svg viewBox="0 0 100 64" aria-hidden="true"><path d="M7 49C11 17 34 9 32 31S46 52 61 32L84 12"/><circle cx="84" cy="12" r="7" fill="currentColor"/></svg>
<h3>Draw a stroke</h3><p>Choose Pen, then drag one finger across the image. Lift to finish. For an arrow, drag from the tail to the point you want to show.</p></article>
<article><svg viewBox="0 0 100 64" aria-hidden="true"><circle cx="39" cy="41" r="6" fill="currentColor"/><circle cx="61" cy="23" r="6" fill="currentColor"/><path d="M28 48 14 59m0-14v14h14M72 16 86 5M72 5h14v14"/></svg>
<h3>Pinch the gallery</h3><p>Spread two fingers over a Library or album grid to enlarge thumbnails. Pinch inward to see more. The original images keep their size.</p></article>
</div>
<details><summary>Make the controls easier to tap</summary><p>Open the Calico menu → Settings → Workspace → Interface size. Choose a larger size, then pin your favorite tools in More tools → Toolbar options.</p></details>
<details><summary>What if a pinch acts like a click?</summary><p>Some touch displays send mouse events only. Use the thumbnail slider in the gallery, or the zoom control below the canvas in Editor. On a trackpad, finish your drawing stroke before pinching to zoom.</p></details></section>'''

"""Self-contained illustrations and controls for the public product tour."""
from html import escape


def choices(label, options, icon):
    items = ''.join(
        f'<button type="button" data-value="{value}" aria-pressed="{str(i == 0).lower()}" '
        f'data-caption="{escape(caption)}">{icon(symbol) if symbol else ""}{text}</button>'
        for i, (value, text, symbol, caption) in enumerate(options))
    return f'<div role="group" class="choices" aria-label="{label}" hidden>{items}</div>'


def editor(icon, shot):
    tools = [
        ('marked', 'Arrow', 'arrow', 'An arrow and outline draw attention to Friday.'),
        ('callout', 'Callout', 'bubble', 'A callout explains why Friday stands out.'),
        ('numbered', 'Steps', 'steps', 'Numbered steps show the reading order.'),
        ('blur', 'Blur', 'blur', 'Blur obscures the completed count.'),
        ('editor', 'Original', 'original', 'The original dashboard without annotations.'),
    ]
    images = ''.join(f'<div data-picture="{name}"{"" if i == 0 else " hidden"}>{shot(name, alt, True)}</div>'
                     for i, (name, _, _, alt) in enumerate(tools))
    return f'''<div class="stage demo" data-state="marked">
    <div class="selection"><i></i><i></i><i></i><i></i><div class="screen">{images}</div></div>
    {choices("Preview an annotation", tools, icon)}
    <span class="sr-only" role="status">{tools[0][3]}</span></div>'''


# Four small sample windows make the recording layout clear even at phone size.
# They illustrate the arrangement, rather than impersonating the app controls.
panes = '''<div class="panes" aria-hidden="true">
<div class="pane"><svg viewBox="0 0 240 120" role="presentation">
<text x="15" y="23" fill="#142943">Weekly visits</text>
<path d="M15 40H225 M15 61H225 M15 82H225 M15 103H225" stroke="#dee7f7"/>
<path d="M15 90 48 71 78 78 113 51 147 61 182 38 222 44V104H15Z" fill="#e1eaff"/>
<path d="M15 90 48 71 78 78 113 51 147 61 182 38 222 44" stroke="#2856ef" stroke-width="4" stroke-linejoin="round" fill="none"/>
<circle cx="182" cy="38" r="5" fill="#fff" stroke="#2856ef" stroke-width="3"/>
</svg></div>
<div class="pane"><svg viewBox="0 0 240 120" role="presentation">
<rect width="240" height="120" fill="#fdd6bd"/><circle cx="160" cy="46" r="29" fill="#ff804a"/>
<path fill="#a67d86" d="M0 58 30 43 66 66 105 57 148 77 191 58 217 47 240 53V90H0Z"/>
<path fill="#394775" d="M0 44 65 74 113 82 160 81 195 74 240 57V110H0Z"/>
<path fill="#327f98" d="M0 84H240V120H0Z"/><path stroke="#a2d6d4" d="M20 95h30m133-4h32m-137 20h48m74-8h30"/>
<path fill="#fff" d="M132 28V87H85Z M137 47V87H163Z"/><path fill="#152b45" d="M78 90H169L154 100H94Z"/>
</svg></div>
<div class="pane"><svg viewBox="0 0 240 120" role="presentation">
<rect width="240" height="120" fill="#20374f"/>
<g fill="none" stroke-width="6" stroke-linecap="round"><path stroke="#7da1fc" d="M22 18h24m-8 17h53M23 101h38"/><path stroke="#ffbba4" d="M58 18h44M51 52h42m-55 33h65"/>
<path stroke="#7be2ba" d="M116 18h41M105 35h89M106 52h60M51 68h28"/><path stroke="#e0e6ff" d="M92 68h61M118 85h81M75 101h22"/></g>
</svg></div>
<div class="pane"><svg viewBox="0 0 240 120" role="presentation">
<text x="15" y="23" fill="#142943">Launch plan</text>
<path stroke="#d7e1ed" d="M15 36H225M15 58H225M15 80H225M15 102H225M60 36v66m41-66v66m41-66v66m41-66v66"/>
<rect x="19" y="40" width="84" height="13" rx="6" fill="#6a55db"/><rect x="77" y="62" width="69" height="13" rx="6" fill="#f69257"/>
<rect x="121" y="84" width="93" height="13" rx="6" fill="#119a86"/><path d="M156 31v77" stroke="#e14457" stroke-width="2" stroke-dasharray="4 3"/>
</svg></div></div>'''


def recording(icon, link):
    layouts = [
        ('grid', 'Grid', 'library', 'Four windows in a grid'),
        ('pair', 'Side by side', 'pair', 'Two windows side by side'),
        ('stack', 'Stacked', 'stack', 'Two windows stacked vertically'),
    ]
    return f'''<section class="recorder demo" data-state="grid">
    <div class="rec-copy"><span class="tag">Multi-window recording</span>
    <h2>Up to four windows. <br>One MP4.</h2>
    <p>Show the code, the page it builds and the numbers behind it. Frame each window separately, choose where the pointer appears and record them together.</p>
    {choices('Preview a recording layout', layouts, icon)}
    {link('/features/#record','Explore recording and editing')}</div>
    <div class="studio"><div class="monitor"><div><b>Layout preview</b><span>MP4</span></div>{panes}
    <div class="timeline" aria-hidden="true">{icon('sound')}<i></i>00:24</div></div>
    <p role="status">{layouts[0][3]}</p></div></section>'''


def panorama(icon, link):
    axes = [
        ('both', 'Panorama', 'pan', 'Capture across and down with a single header row.'),
        ('vertical', 'Vertical', 'vertical', 'Follow a long list down the page.'),
        ('horizontal', 'Horizontal', 'horizontal', 'Pan across a timeline or wide table.'),
    ]
    rows = [('Team', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'),
            ('Design', 8, 12, 10, 14, 16, 9, 7), ('Studio', 12, 7, 8, 9, 14, 11, 9),
            ('Media', 14, 16, 9, 8, 12, 10, 7), ('Product', 7, 11, 12, 12, 10, 16, 7),
            ('Events', 6, 8, 12, 11, 7, 14, 16), ('Research', 10, 7, 8, 7, 11, 12, 14)]
    sheet = ''.join(f'<span class="cell-{value if isinstance(value,int) else "title"}">{value}</span>'
                    for row in rows for value in row)
    return f'''<article class="demo" data-state="both"><div class="paper spreadsheet" aria-hidden="true">
    <div class="sheet">{sheet}<i></i></div></div>
    <div class="example-copy"><span class="tag">Scrolling capture</span><h3>The whole sheet in one image.</h3>
    <p>Mark frozen rows and columns once. Scroll automatically or by hand, then trim repeated strips where the views join.</p>
    {choices('Preview a scrolling direction', axes, icon)}
    <span class="sr-only" role="status">{axes[0][3]}</span>{link("/features/#scroll","Explore Panorama")}</div></article>'''


def album(icon, link):
    layouts = [
        ('walk', 'Walkthrough', '', 'One step per page'),
        ('compare', 'Comparison', '', 'Two images side by side'),
        ('story', 'Storyboard', '', 'Six images across two rows'),
    ]
    pictures = ''.join(f'<div><span>{i}</span><img loading="lazy" width="1664" height="1040" src="/assets/{name}.webp" alt=""></div>'
                       for i, name in enumerate(('marked', 'callout', 'numbered', 'gallery', 'move', 'albums'), 1))
    return f'''<article class="demo" data-state="walk"><div class="paper book" aria-hidden="true">
    <div class="guide"><b>Project review</b><div>{pictures}</div></div><strong>PDF</strong></div>
    <div class="example-copy"><span class="tag">Step Recorder &amp; albums</span><h3>Turn clicks into a PDF guide.</h3>
    <p>Capture steps as you click, then edit captions and reorder the shots. For a custom guide, start with an album template.</p>
    {choices('Preview three album templates', layouts, icon)}
    <span class="sr-only" role="status">{layouts[0][3]}</span>{link("/help/#steps","Watch Step Recorder")}</div></article>'''

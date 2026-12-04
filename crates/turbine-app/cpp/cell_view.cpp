#include "cell_view.h"

#include "turbine-app/src/bridge.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QDir>
#include <QtCore/QHash>
#include <QtGui/QClipboard>
#include <QtCore/QSettings>
#include <QtCore/QElapsedTimer>
#include <cstdio>
#include <QtGui/QFontDatabase>
#include <QtGui/QFontMetricsF>
#include <QtGui/QGuiApplication>
#include <QtGui/QKeyEvent>
#include <QtGui/QPainter>
#include <QtGui/QPainterPath>
#include <QtGui/QImageReader>
#include <thread>
#include <QtQuick/QQuickWindow>

#include <algorithm>
#include <cmath>

namespace {

QColor rgb(uint32_t c) { return QColor((c >> 16) & 0xff, (c >> 8) & 0xff, c & 0xff); }

// The IBM VGA 9x16 text-mode font (the Oldschool PC Font Pack's PxPlus
// version: the DOS glyphs plus most of Unicode's European and symbol
// ranges), then Ac437's, then good monospace fonts for anything else. The
// desktop's monospace font when none of those is installed. TURBINE_FONT
// overrides ("Family 16", "Family"; a size in pixels).
// The fonts Turbine draws with, bundled beside the program (the package's
// share/turbine/fonts: the VGA ROM's, UbuntuMono Nerd Font Mono, DejaVu Sans
// Mono), loaded once - the same faces whatever the machine has installed.
// (TURBINE_FONT_DIR: another folder; a build without them: the desktop's.)
void loadBundledFonts()
{
    static bool done = false;
    if (done) return;
    done = true;
    QString dir = qEnvironmentVariable("TURBINE_FONT_DIR");
    if (dir.isEmpty()) dir = QCoreApplication::applicationDirPath() + QStringLiteral("/../share/turbine/fonts");
    const QDir d(dir);
    for (const QString& f : d.entryList({ QStringLiteral("*.ttf"), QStringLiteral("*.otf") }, QDir::Files))
        QFontDatabase::addApplicationFont(d.filePath(f));
}

QFont baseFont()
{
    loadBundledFonts();
    const QString env = qEnvironmentVariable("TURBINE_FONT").trimmed();
    QFont f;
    if (!env.isEmpty()) {
        const int sp = env.lastIndexOf(QLatin1Char(' '));
        bool ok = false;
        const double size = sp > 0 ? env.mid(sp + 1).toDouble(&ok) : 0;
        f.setFamilies({ ok ? env.left(sp) : env, QStringLiteral("PxPlus IBM VGA 9x16"), QStringLiteral("UbuntuMono Nerd Font Mono"), QStringLiteral("DejaVu Sans Mono") });
        f.setPixelSize(ok && size > 0 ? int(size) : 14);
    } else if (QFontDatabase::hasFamily(QStringLiteral("PxPlus IBM VGA 9x16")) || QFontDatabase::hasFamily(QStringLiteral("Ac437 IBM VGA 9x16"))) {
        f.setFamilies({ QStringLiteral("PxPlus IBM VGA 9x16"), QStringLiteral("Ac437 IBM VGA 9x16"),
                        QStringLiteral("UbuntuMono Nerd Font Mono"), QStringLiteral("DejaVu Sans Mono") });
        // 14 pixels: a little under the font's own 16, so more fits.
        f.setPixelSize(14);
    } else {
        f = QFontDatabase::systemFont(QFontDatabase::FixedFont);
    }
    f.setStyleHint(QFont::Monospace);
    f.setFixedPitch(true);
    f.setKerning(false);
    return f;
}

// Pixel fonts from the DOS era have one weight: emphasis there is a bright
// colour, and a synthesised bold or slant only smears the glyphs.
bool singleFace(const QFont& f)
{
    const QString fam = f.families().value(0, f.family());
    return fam.startsWith(QLatin1String("PxPlus")) || fam.startsWith(QLatin1String("Px437")) || fam.startsWith(QLatin1String("Ac437")) || fam.startsWith(QLatin1String("Mx437"));
}

} // namespace

CellView::CellView(QQuickItem* parent)
    : QQuickPaintedItem(parent)
{
    setFlag(ItemHasContents);
    setFlag(ItemIsFocusScope);
    setFocus(true);
    setAcceptedMouseButtons(Qt::AllButtons);
    setAcceptHoverEvents(true);
    setAntialiasing(false);
    setOpaquePainting(true);
    setFillColor(Qt::black);

    m_font = baseFont();
    // VGA mode: the PxPlus fonts are the VGA ROM's glyphs on a square grid;
    // drawn at whole multiples of 16 px they land exactly on pixels.
    m_vga = qEnvironmentVariable("TURBINE_FONT").trimmed().isEmpty() && QFontDatabase::hasFamily(QStringLiteral("PxPlus IBM VGA 9x16"))
        && QFontDatabase::hasFamily(QStringLiteral("PxPlus IBM VGA 8x16"));
    for (auto [font, fam] : { std::pair { &m_vga9, "PxPlus IBM VGA 9x16" }, std::pair { &m_vga8, "PxPlus IBM VGA 8x16" } }) {
        font->setFamilies({ QString::fromLatin1(fam), QStringLiteral("UbuntuMono Nerd Font Mono"), QStringLiteral("DejaVu Sans Mono") });
        font->setStyleHint(QFont::Monospace);
        font->setFixedPitch(true);
        font->setKerning(false);
        font->setHintingPreference(QFont::PreferNoHinting);
    }
    m_bold = m_font;
    m_italic = m_font;
    if (!singleFace(m_font)) {
        m_bold.setBold(true);
        m_italic.setItalic(true);
    }
    m_boldItalic = m_bold;
    if (!singleFace(m_font)) m_boldItalic.setItalic(true);
    // The zoom (Ctrl+= / Ctrl+- / Ctrl+0), kept between runs; a little
    // under the VGA's own size by default.
    m_zoom = std::clamp(QSettings(QStringLiteral("turbine"), QStringLiteral("view")).value(QStringLiteral("zoom"), 0.85).toDouble(), 0.5, 3.0);
    applyZoom();

    m_blink.setInterval(530);
    connect(&m_blink, &QTimer::timeout, this, [this] {
        m_cursorOn = !m_cursorOn;
        update();
    });
    m_blink.start();
    m_timer.setSingleShot(true);
    connect(&m_timer, &QTimer::timeout, this, &CellView::tick);
    m_timer.start(0);
    m_menusJson = QString::fromStdString(std::string(turbine::app_menus_json()));

    // For tests: TURBINE_SHOT=file.png saves the window after
    // TURBINE_SHOT_DELAY ms (default 1500) and quits (run it offscreen).
    const QString shot = qEnvironmentVariable("TURBINE_SHOT");
    if (!shot.isEmpty()) {
        const int delay = qEnvironmentVariableIntValue("TURBINE_SHOT_DELAY");
        QTimer::singleShot(delay > 0 ? delay : 1500, this, [this, shot] {
            if (QQuickWindow* w = window()) w->grabWindow().save(shot);
            QCoreApplication::quit();
        });
    }
}

void CellView::command(const QString& cmd)
{
    turbine::app_command(rust::Str(cmd.toStdString()));
    afterInput();
}

void CellView::relayout()
{
    const int cols = std::max(20, int(width() / m_cw));
    const int rows = std::max(8, int(height() / m_ch));
    if (cols != m_cols || rows != m_rows) {
        m_cols = cols;
        m_rows = rows;
        turbine::app_resize(cols, rows);
        afterInput();
    }
}

// The cell's size at the zoom: the VGA's 9 x 21.6 cell scaled, or the
// font at its size times the zoom.
void CellView::applyZoom()
{
    if (m_vga) {
        // A 9-dot cell 9 px wide; 16 lines at 4:3 (720x400 on a 4:3 tube)
        // make it 16 x 1.35 = 21.6 px tall. (8-dot VB-DOS: 640x400, the
        // same cell: 8 dots x 1.125 wide, 16 lines x 1.35.)
        m_cw = 9 * m_zoom;
        m_ch = 21.6 * m_zoom;
        setSmooth(true);
        return;
    }
    if (m_basePx <= 0) m_basePx = m_font.pixelSize() > 0 ? m_font.pixelSize() : 14;
    const int px = std::max(6, int(std::lround(m_basePx * m_zoom / 0.85)));
    for (QFont* f : { &m_font, &m_bold, &m_italic, &m_boldItalic }) f->setPixelSize(px);
    QFontMetricsF fm(m_font);
    // Whole pixels per cell, so lines and glyphs land on the same grid.
    m_cw = std::ceil(fm.horizontalAdvance(QLatin1Char('M')));
    m_ch = std::ceil(fm.lineSpacing());
    m_ascent = fm.ascent() + (m_ch - fm.lineSpacing()) / 2;
}

void CellView::zoomBy(int step)
{
    m_zoom = step == 0 ? 0.85 : std::clamp(m_zoom * (step > 0 ? 1.1 : 1 / 1.1), 0.5, 3.0);
    QSettings(QStringLiteral("turbine"), QStringLiteral("view")).setValue(QStringLiteral("zoom"), m_zoom);
    applyZoom();
    relayout();
    update();
}

void CellView::geometryChange(const QRectF& now, const QRectF& old)
{
    QQuickPaintedItem::geometryChange(now, old);
    relayout();
}

void CellView::tick()
{
    const int next = turbine::app_tick();
    if (next < 0) {
        QCoreApplication::quit();
        return;
    }
    const QString copied = QString::fromStdString(std::string(turbine::app_take_clipboard()));
    if (!copied.isEmpty()) QGuiApplication::clipboard()->setText(copied);
    applyWindowOp();
    const QString t = QString::fromStdString(std::string(turbine::app_title()));
    if (t != m_title) {
        m_title = t;
        emit titleChanged();
    }
    if (turbine::app_dirty()) {
        m_frame = std::make_shared<turbine::Frame>(turbine::app_frame());
        if (m_vga) {
            // Texture pixels per dot: enough that the stretch only ever
            // shrinks (sharp, even dots), so 2 at 100-200% scales.
            const qreal dpr = window() ? window()->effectiveDevicePixelRatio() : 1;
            // (At least 2, so the averaging shrink has dots to average.)
            m_k = std::clamp(int(std::ceil(dpr * m_ch / 16 - 0.05)) + 1, 2, 4);
            m_dots = m_frame->dots == 8 ? 8 : 9;
            // (The whole item, the strip past the last cell included, so every
            // cell stretches by the same amount.)
            m_vgaSize = QSize(std::max(m_frame->cols * m_dots * m_k, int(std::lround(width() / m_cw * m_dots * m_k))),
                              std::max(m_frame->rows * 16 * m_k, int(std::lround(height() / m_ch * 16 * m_k))));
        }
        update();
        // Check marks and enabled items may have changed.
        const QString menus = QString::fromStdString(std::string(turbine::app_menus_json()));
        if (menus != m_menusJson) {
            m_menusJson = menus;
            emit menusChanged();
        }
    }
    m_timer.start(next);
}

void CellView::afterInput()
{
    // Run a tick soon (coalescing a burst of input into one paint).
    if (!m_timer.isActive() || m_timer.remainingTime() > 1) m_timer.start(0);
    // (Typing shows the cursor at once, its blink started over.)
    m_cursorOn = true;
    m_blink.start();
}

QPoint CellView::cellAt(QPointF pos) const
{
    return QPoint(int(std::floor(pos.x() / m_cw)), int(std::floor(pos.y() / m_ch)));
}

bool CellView::event(QEvent* e)
{
    // Tab and Shift+Tab are Turbine's (dialogs, editors), not focus moves.
    if (e->type() == QEvent::KeyPress) {
        auto* k = static_cast<QKeyEvent*>(e);
        if (k->key() == Qt::Key_Tab || k->key() == Qt::Key_Backtab) {
            keyPressEvent(k);
            return true;
        }
    }
    return QQuickPaintedItem::event(e);
}

// A modifier key itself (Shift, Ctrl, Alt, Super): Turbine notices one
// tapped alone (Right Shift in the AI box: a new line).
static bool isModifier(int k)
{
    return k == Qt::Key_Shift || k == Qt::Key_Control || k == Qt::Key_Alt || k == Qt::Key_Meta || k == Qt::Key_Super_L || k == Qt::Key_Super_R || k == Qt::Key_AltGr;
}

void CellView::keyPressEvent(QKeyEvent* e)
{
    if (isModifier(e->key())) {
        if (!e->isAutoRepeat())
            turbine::app_mod_key(true, e->nativeScanCode());
    }
    const auto mods = e->modifiers();
    // Zoom, as VS Code's: Ctrl+= (or +) bigger, Ctrl+- smaller, Ctrl+0 back.
    if ((mods & Qt::ControlModifier) && !(mods & (Qt::AltModifier | Qt::MetaModifier))) {
        const int k = e->key();
        if (k == Qt::Key_Equal || k == Qt::Key_Plus || k == Qt::Key_Minus || k == Qt::Key_Underscore || (k == Qt::Key_0 && !(mods & Qt::ShiftModifier))) {
            zoomBy(k == Qt::Key_0 ? 0 : (k == Qt::Key_Minus || k == Qt::Key_Underscore) ? -1 : 1);
            e->accept();
            return;
        }
    }
    // Before a key that may paste, Turbine learns what the desktop copied.
    if ((mods & Qt::ControlModifier) || (e->key() == Qt::Key_Insert && (mods & Qt::ShiftModifier)))
        turbine::app_set_clipboard(rust::Str(QGuiApplication::clipboard()->text().toStdString()));
    const std::string text = e->text().toStdString();
    const bool used = e->isAutoRepeat() ? turbine::app_key_kind(1, e->key(), uint32_t(mods), rust::Str(text))
                                        : turbine::app_key(e->key(), uint32_t(mods), rust::Str(text));
    if (used) {
        e->accept();
        afterInput();
    } else {
        e->ignore();
    }
}

// Let go: terminal programs using kitty's keyboard protocol may want it.
void CellView::keyReleaseEvent(QKeyEvent* e)
{
    if (e->isAutoRepeat()) return;
    if (isModifier(e->key())) {
        turbine::app_mod_key(false, e->nativeScanCode());
        e->accept();
        afterInput();
        return;
    }
    turbine::app_key_kind(2, e->key(), uint32_t(e->modifiers()), rust::Str(e->text().toStdString()));
    e->accept();
    afterInput();
}

static int buttonOf(Qt::MouseButton b)
{
    switch (b) {
    case Qt::RightButton: return 2;
    case Qt::MiddleButton: return 3;
    default: return 1;
    }
}

// Turbine's own title bar: the frame off or on as the setting says, and
// what its buttons asked for (a move only works inside a press, so
// presses check at once).
void CellView::applyWindowOp()
{
    QQuickWindow* w = window();
    if (!w) return;
    const bool own = turbine::app_own_title_bar();
    if (own != w->flags().testFlag(Qt::FramelessWindowHint)) {
        // (The desktop's frame only goes or comes back when the window is
        // shown again: decorations are settled when it's mapped.)
        const bool shown = w->isVisible();
        const auto vis = w->visibility();
        const QRect geo = w->geometry();
        if (shown) w->hide();
        w->setFlag(Qt::FramelessWindowHint, own);
        if (shown) {
            w->setGeometry(geo);
            if (vis == QWindow::Maximized) w->showMaximized();
            else if (vis == QWindow::FullScreen) w->showFullScreen();
            else w->show();
        }
    }
    switch (turbine::app_window_op()) {
    case 1: w->showMinimized(); break;
    case 2: if (w->visibility() == QWindow::Maximized) w->showNormal(); else w->showMaximized(); break;
    case 3: w->close(); break;
    case 4: w->startSystemMove(); break;
    // Full screen: toggled (F11), entered and left (Zen mode).
    case 5: if (w->visibility() == QWindow::FullScreen) w->showNormal(); else w->showFullScreen(); break;
    case 6: if (w->visibility() != QWindow::FullScreen) w->showFullScreen(); break;
    case 7: if (w->visibility() == QWindow::FullScreen) w->showNormal(); break;
    default: break;
    }
}

void CellView::mousePressEvent(QMouseEvent* e)
{
    forceActiveFocus();
    const QPoint c = cellAt(e->position());
    m_buttons |= e->button();
    if (e->button() == Qt::MiddleButton)
        turbine::app_set_clipboard(rust::Str(QGuiApplication::clipboard()->text(QClipboard::Selection).toStdString()));
    turbine::app_mouse(0, buttonOf(e->button()), c.x(), c.y(), uint32_t(e->modifiers()));
    applyWindowOp();
    m_lastCell = c;
    e->accept();
    afterInput();
}

void CellView::mouseDoubleClickEvent(QMouseEvent* e)
{
    // Turbine counts clicks itself, and Qt has already sent this click as a
    // press: passing it on again made a double-click a triple (a folder
    // opened, then the one that moved under the pointer).
    e->accept();
}

void CellView::mouseReleaseEvent(QMouseEvent* e)
{
    const QPoint c = cellAt(e->position());
    m_buttons &= ~e->button();
    turbine::app_mouse(1, buttonOf(e->button()), c.x(), c.y(), uint32_t(e->modifiers()));
    e->accept();
    afterInput();
}

void CellView::mouseMoveEvent(QMouseEvent* e)
{
    const QPoint c = cellAt(e->position());
    if (c == m_lastCell) return;
    m_lastCell = c;
    const int b = (e->buttons() & Qt::LeftButton) ? 1 : (e->buttons() & Qt::RightButton) ? 2 : 3;
    turbine::app_mouse(2, b, c.x(), c.y(), uint32_t(e->modifiers()));
    afterInput();
}

void CellView::hoverMoveEvent(QHoverEvent* e)
{
    const QPoint c = cellAt(e->position());
    if (c == m_lastCell) return;
    m_lastCell = c;
    turbine::app_mouse(3, 0, c.x(), c.y(), uint32_t(e->modifiers()));
    afterInput();
}

// The mouse left the window: no tooltip stays behind.
void CellView::hoverLeaveEvent(QHoverEvent* e)
{
    m_lastCell = QPoint(-1, -1);
    turbine::app_mouse(3, 0, -1, -1, uint32_t(e->modifiers()));
    afterInput();
}

void CellView::wheelEvent(QWheelEvent* e)
{
    // Trackpads send pixels, wheels send angles: one step per 120 or per cell height.
    // Sideways (a trackpad's swipe, a tilting wheel) by cell widths.
    const QPoint px = e->pixelDelta();
    // (A trackpad's fingers touching: the scroll follows them until they
    // lift, then glides on - Turbine's, not before.)
    if (e->phase() == Qt::ScrollBegin) {
        turbine::app_mouse(8, 0, -1, -1, 0);
    }
    m_wheel += px.isNull() ? e->angleDelta().y() / 120.0 : px.y() / m_ch;
    m_hwheel += px.isNull() ? e->angleDelta().x() / 120.0 : px.x() / m_cw;
    const QPoint c = cellAt(e->position());
    while (std::abs(m_wheel) >= 1) {
        const bool up = m_wheel > 0;
        turbine::app_mouse(up ? 4 : 5, 0, c.x(), c.y(), uint32_t(e->modifiers()));
        m_wheel += up ? -1 : 1;
    }
    while (std::abs(m_hwheel) >= 1) {
        // (Content follows the fingers: a swipe left shows what's right.)
        const bool left = m_hwheel > 0;
        turbine::app_mouse(left ? 6 : 7, 0, c.x(), c.y(), uint32_t(e->modifiers()));
        m_hwheel += left ? -1 : 1;
    }
    if (e->phase() == Qt::ScrollEnd) {
        m_wheel = 0;
        m_hwheel = 0;
        turbine::app_mouse(9, 0, -1, -1, 0);
    }
    e->accept();
    afterInput();
}

// Powerline's pieces (U+E0B0-E0B3 arrows, E0B4-E0B7 rounded caps): the
// font's own glyph, its ink fitted to the cell - they join the blocks
// beside them, so they fill it exactly, centred, not a pixel over.
static bool fitPowerline(QPainter* p, char32_t c, const QRectF& r, const QColor& fg)
{
    if (c < 0xE0B0 || c > 0xE0B7) return false;
    const QString s = QString::fromUcs4(&c, 1);
    const QRectF ink = QFontMetricsF(p->font()).tightBoundingRect(s);
    if (ink.isEmpty()) return false;
    // (Its flat side a pixel over onto the block it joins, so no stripe of
    // the cell's own background shows between them where edges round.)
    const bool pointsLeft = c == 0xE0B2 || c == 0xE0B3 || c == 0xE0B6 || c == 0xE0B7;
    const QRectF to = pointsLeft ? r.adjusted(0, 0, 1, 0) : r.adjusted(-1, 0, 0, 0);
    p->save();
    p->setRenderHint(QPainter::Antialiasing, true);
    p->setRenderHint(QPainter::TextAntialiasing, true);
    p->setPen(fg);
    p->translate(to.topLeft());
    p->scale(to.width() / ink.width(), to.height() / ink.height());
    p->drawText(QPointF(-ink.left(), -ink.top()), s);
    p->restore();
    return true;
}

// An overlay scroll bar's slider (Turbine's own U+10FF00…07: vertical top,
// middle, bottom, alone; then sideways): a thin pill along the cell's far
// edge, rounded at its ends, as VS Code's and macOS's.
static bool sliderShape(QPainter* p, char32_t c, const QRectF& r, const QColor& fg)
{
    if (c < 0x10FF00 || c > 0x10FF07) return false;
    const bool across = c >= 0x10FF04;
    const int piece = int(c - (across ? 0x10FF04 : 0x10FF00));
    const qreal thick = std::max<qreal>(3, std::round((across ? r.height() : r.width()) * 0.45));
    const qreal margin = std::max<qreal>(1, std::round(thick / 4));
    // (The bar along the far side; a cap's round end inside its cell.)
    QRectF bar = across ? QRectF(r.left(), r.bottom() - margin - thick, r.width(), thick) : QRectF(r.right() - margin - thick, r.top(), thick, r.height());
    const qreal rad = thick / 2;
    const qreal inset = std::round((across ? r.width() : r.height()) * 0.15);
    const bool start = piece == 0 || piece == 3, end = piece == 2 || piece == 3;
    if (across) {
        if (start) bar.setLeft(bar.left() + inset);
        if (end) bar.setRight(bar.right() - inset);
    } else {
        if (start) bar.setTop(bar.top() + inset);
        if (end) bar.setBottom(bar.bottom() - inset);
    }
    // (Pieces meet seamlessly: the round part only at the slider's ends.)
    QRectF shape = bar;
    if (!start) { if (across) shape.setLeft(shape.left() - rad); else shape.setTop(shape.top() - rad); }
    if (!end) { if (across) shape.setRight(shape.right() + rad); else shape.setBottom(shape.bottom() + rad); }
    p->save();
    p->setRenderHint(QPainter::Antialiasing, true);
    p->setClipRect(r);
    p->setPen(Qt::NoPen);
    p->setBrush(fg);
    p->drawRoundedRect(shape, rad, rad);
    p->restore();
    return true;
}

// A glyph's outline (the font's shape), from its cell's top-left, kept.
static const QPainterPath& glyphPath(const QFont& f, const QString& s, qreal ascent)
{
    static QHash<QString, QPainterPath> paths;
    const QString key = s + QChar(0) + f.key() + QChar(0) + QString::number(ascent);
    auto at = paths.find(key);
    if (at == paths.end()) {
        if (paths.size() > 2048) paths.clear();
        QPainterPath path;
        path.addText(QPointF(0, ascent), f, s);
        at = paths.insert(key, path);
    }
    return *at;
}

// A cell's place on the screen's own pixels: the painter's transform and
// the screen's scale (130%: a logical pixel is 1.3 of them) both counted,
// its edges rounded to whole screen pixels - neighbours meet, no gaps -
// and given back in the painter's own (untransformed) units.
static QRectF onScreenPixels(QPainter* p, const QRectF& r)
{
    const qreal dpr = p->device() ? p->device()->devicePixelRatioF() : 1;
    const QRectF dev = p->transform().mapRect(r);
    const qreal l = std::round(dev.left() * dpr) / dpr, t = std::round(dev.top() * dpr) / dpr;
    const qreal rt = std::round(dev.right() * dpr) / dpr, b = std::round(dev.bottom() * dpr) / dpr;
    return QRectF(l, t, rt - l, b - t);
}

QImage CellView::shadeTile(char32_t c, const QColor& fg, const QColor& bg)
{
    // The glyph drawn at its own size (16 px, a dot a pixel, no smoothing):
    // its dots as they are, the tile the shade repeats.
    static QHash<QString, QImage> tiles;
    const QString key = QString::number(uint(c)) + QLatin1Char(' ') + fg.name(QColor::HexArgb) + bg.name(QColor::HexArgb) + QString::number(m_dpr);
    auto at = tiles.constFind(key);
    if (at != tiles.constEnd()) return *at;
    QImage img(8, 16, QImage::Format_ARGB32_Premultiplied);
    img.fill(bg);
    // (A tile pixel a screen pixel, at 130% too.)
    img.setDevicePixelRatio(m_dpr);
    QPainter q(&img);
    QFont f = m_vga8;
    f.setPixelSize(16);
    f.setStyleStrategy(QFont::NoAntialias);
    q.setFont(f);
    q.setPen(fg);
    q.drawText(QPointF(0, 12), QString::fromUcs4(&c, 1));
    q.end();
    if (tiles.size() > 256) tiles.clear();
    tiles.insert(key, img);
    return img;
}

void CellView::drawFitted(QPainter* p, const QString& s, const QRectF& cell, qreal ascent)
{
    // Its ink's box, from the baseline (the font's or a fallback's glyph):
    // measured once per symbol and font.
    static QHash<QString, QRectF> measured;
    const QString key = s + QChar(0) + p->font().key();
    auto at = measured.constFind(key);
    if (at == measured.constEnd()) {
        if (measured.size() > 4096) measured.clear();
        at = measured.insert(key, QFontMetricsF(p->font()).tightBoundingRect(s));
    }
    const QRectF ink = *at;
    const qreal top = cell.y() + ascent + ink.top(), bottom = cell.y() + ascent + ink.bottom();
    const bool fits = ink.isEmpty() || (top >= cell.top() - 0.01 && bottom <= cell.bottom() + 0.01);
    if (fits) {
        p->drawText(QPointF(cell.x(), cell.y() + ascent), s);
        return;
    }
    // (Its own size, as its font draws it; only moved up or down so it's
    // inside its row - a fallback font's ▶ sat high and poked above.)
    qreal dy = 0;
    if (top < cell.top()) dy = cell.top() - top;
    else if (bottom > cell.bottom()) dy = cell.bottom() - bottom;
    // (Taller than the row itself: centred on it.)
    if (ink.height() > cell.height()) dy = cell.center().y() - (top + bottom) / 2;
    p->drawText(QPointF(cell.x(), cell.y() + ascent + dy), s);
}

bool CellView::drawShape(QPainter* p, char32_t c, const QRectF& r, const QColor& fg, const QColor& bg)
{
    // (Everything else - box lines, blocks, shades, braille - is the font's.)
    Q_UNUSED(bg);
    if (fitPowerline(p, c, r, fg)) return true;
    // (Turbine's own slider characters: no font has them.)
    return sliderShape(p, c, r, fg);
}

void CellView::drawPictures(QPainter* p)
{
    if (!m_frame) return;
    for (const auto& im : m_frame->images) {
        const QString path = QString::fromStdString(std::string(im.path));
        std::unique_lock<std::mutex> lock(m_picMutex);
        auto it = m_pictures.find(path);
        if (it == m_pictures.end()) {
            // (Read off the UI thread; drawn when it's in.)
            if (!m_loading.contains(path)) {
                m_loading.insert(path);
                std::thread([this, path] {
                    QImageReader r(path);
                    r.setAutoTransform(true);
                    QImage img = r.read();
                    QMetaObject::invokeMethod(this, [this, path, img] {
                        {
                            std::lock_guard<std::mutex> g(m_picMutex);
                            m_loading.remove(path);
                            m_pictures.insert(path, img);
                        }
                        update();
                    }, Qt::QueuedConnection);
                }).detach();
            }
            continue;
        }
        const QImage img = it.value();
        lock.unlock();
        if (img.isNull()) continue;
        const QRectF cell(im.x * m_cw, im.y * m_ch, im.w * m_cw, im.h * m_ch);
        QSizeF sz = QSizeF(img.size()).scaled(cell.size(), Qt::KeepAspectRatio);
        const QRectF target(cell.x() + (cell.width() - sz.width()) / 2, cell.y() + (cell.height() - sz.height()) / 2, sz.width(), sz.height());
        p->save();
        p->setClipRect(QRectF(im.clip_x * m_cw, im.clip_y * m_ch, im.clip_w * m_cw, im.clip_h * m_ch));
        p->setRenderHint(QPainter::SmoothPixmapTransform, true);
        p->drawImage(target, img);
        p->restore();
    }
}

void CellView::paintVga(QPainter* p)
{
    static const bool timing = !qEnvironmentVariable("TURBINE_TIMING").isEmpty();
    QElapsedTimer clock;
    clock.start();
    struct Done { QElapsedTimer& c; ~Done() { if (timing) fprintf(stderr, "paint %.2f ms\n", c.nsecsElapsed() / 1e6); } } done { clock };
    const turbine::Frame& f = *m_frame;
    const int cols = f.cols, rows = f.rows;
    // Text mode's dots, drawn straight onto the screen under a scale (a
    // dot is m_cw / 9 by m_ch / 16 of it): Qt rasterizes each glyph at its
    // true size, anti-aliased, so letters come out even at any zoom, with
    // no picture of the screen to shrink each frame.
    const int k = 1;
    const int gw = m_dots * k, gh = 16 * k;
    QPainter* screen = p;
    p->save();
    p->scale(m_cw / qreal(m_dots), m_ch / 16.0);
    p->setRenderHint(QPainter::Antialiasing, false);
    p->setRenderHint(QPainter::TextAntialiasing, true);
    QFont font = m_dots == 8 ? m_vga8 : m_vga9;
    font.setPixelSize(16 * k);
    p->setFont(font);
    const int ascent = 12 * k;
    if (!f.cells.empty()) p->fillRect(QRectF(0, 0, width() / m_cw * m_dots + 1, height() / m_ch * 16 + 1), rgb(f.cells[0].bg));
    for (int y = 0; y < rows; ++y) {
        int x = 0;
        while (x < cols) {
            const auto& c = f.cells[size_t(y * cols + x)];
            const uint32_t bg = (c.flags & 8) ? c.fg : c.bg;
            int x1 = x + 1;
            while (x1 < cols) {
                const auto& n = f.cells[size_t(y * cols + x1)];
                if (((n.flags & 8) ? n.fg : n.bg) != bg) break;
                ++x1;
            }
            p->fillRect(QRect(x * gw, y * gh, (x1 - x) * gw, gh), rgb(bg));
            x = x1;
        }
    }
    for (int y = 0; y < rows; ++y) {
        int x = 0;
        while (x < cols) {
            const auto& c = f.cells[size_t(y * cols + x)];
            if (c.flags & 32) { ++x; continue; }
            const QColor fg = rgb((c.flags & 8) ? c.bg : c.fg);
            const int w = (c.flags & 16) ? 2 : 1;
            int x1 = x + w;
            if (!(c.text.size() == 1 && c.text.data()[0] == ' ')) {
                // Runs of plain ASCII in one colour; one cell at a time otherwise.
                QString run = QString::fromUtf8(c.text.data(), int(c.text.size()));
                if (c.text.size() == 1 && uint8_t(c.text.data()[0]) < 0x80 && w == 1) {
                    while (x1 < cols) {
                        const auto& n = f.cells[size_t(y * cols + x1)];
                        if (n.fg != c.fg || n.bg != c.bg || n.flags != c.flags || n.text.size() != 1 || uint8_t(n.text.data()[0]) >= 0x80) break;
                        run += QLatin1Char(n.text.data()[0]);
                        ++x1;
                    }
                }
                const char32_t ch = run.size() == 1 ? run.at(0).unicode()
                    : (run.size() == 2 && run.at(0).isHighSurrogate()) ? QChar::surrogateToUcs4(run.at(0), run.at(1)) : 0;
                if (ch >= 0x2591 && ch <= 0x2593) {
                    // Shades (a scroll bar's track): the 8-dot face's own
                    // dots, a dot a screen pixel, laid on the screen's grid -
                    // each row continues the one above, no seams. (The 9-dot
                    // face leaves these a blank ninth column.)
                    const QRectF snapped = onScreenPixels(p, QRectF(x * gw, y * gh, w * gw, gh));
                    const QColor bgc = rgb((c.flags & 8) ? c.fg : c.bg);
                    p->save();
                    p->resetTransform();
                    m_dpr = p->device() ? p->device()->devicePixelRatioF() : 1;
                    p->fillRect(snapped, QBrush(shadeTile(ch, fg, bgc)));
                    p->restore();
                } else if (ch >= 0x2500 && ch <= 0x259F) {
                    // Box lines, blocks, shades: the font's glyph, its cell
                    // set on whole screen pixels - so a pane's sides and a
                    // scroll bar's track run on unbroken from row to row.
                    const QRectF snapped = onScreenPixels(p, QRectF(x * gw, y * gh, w * gw, gh));
                    // (Its outline - the font's own shape - filled without
                    // smoothing: its edges fall exactly on the cell's whole
                    // pixels, no half-covered row where cells meet.)
                    p->save();
                    p->resetTransform();
                    p->translate(snapped.topLeft());
                    p->scale(snapped.width() / (w * gw), snapped.height() / gh);
                    p->setRenderHint(QPainter::Antialiasing, false);
                    p->fillPath(glyphPath(p->font(), run, ascent), fg);
                    p->restore();
                } else if ((ch >= 0xE0B0 && ch <= 0xE0B7) || (ch >= 0x10FF00 && ch <= 0x10FF07)) {
                    // (Powerline's pieces fitted to the cell, on the screen's
                    // own pixels; Turbine's slider.)
                    const QRectF snapped = onScreenPixels(p, QRectF(x * gw, y * gh, gw, gh));
                    const QTransform t = p->transform();
                    p->save();
                    p->resetTransform();
                    QFont f = p->font();
                    f.setPixelSize(std::max(1, int(std::round(16 * t.m22()))));
                    p->setFont(f);
                    const bool drawn = drawShape(p, ch, snapped, fg, rgb((c.flags & 8) ? c.fg : c.bg));
                    p->restore();
                    if (!drawn) {
                        p->setPen(fg);
                        p->drawText(QPoint(x * gw, y * gh + ascent), run);
                    }
                } else {
                    p->setPen(fg);
                    // (A symbol the VGA font hasn't comes from a fallback
                    // font, maybe placed higher - ▶ poked above its row:
                    // moved into it, its size kept.)
                    const QRectF cell(x * gw, y * gh, w * gw, gh);
                    if (run.size() > 0 && run.at(0).unicode() >= 0x80) drawFitted(p, run, cell, ascent);
                    else p->drawText(QPoint(x * gw, y * gh + ascent), run);
                    // Icons (Nerd Font's, from the Private Use Area) come
                    // from a thin outline font: drawn again a dot over, so
                    // their strokes are as heavy as the VGA font's.
                    if ((ch >= 0xE000 && ch <= 0xF8FF) || (run.size() == 2 && run.at(0).isHighSurrogate()))
                        drawFitted(p, run, cell.translated(0.5, 0), ascent);
                }
            }
            if (c.flags & 4) p->fillRect(QRect(x * gw, y * gh + 15 * k, (x1 - x) * gw, k), fg);
            x = x1;
        }
    }
    // The cursor: VGA's two bottom scan lines, or the whole cell.
    if (f.cursor_shape >= 0 && f.cursor_x < cols && f.cursor_y < rows && hasActiveFocus() && (m_cursorOn || !f.cursor_blink)) {
        const auto& c = f.cells[size_t(f.cursor_y * cols + f.cursor_x)];
        const QRect r(f.cursor_x * gw, f.cursor_y * gh, ((c.flags & 16) ? 2 : 1) * gw, gh);
        const QColor fg = rgb(c.fg);
        if (f.cursor_shape == 0) p->fillRect(QRect(r.x(), r.y() + 14 * k, r.width(), 2 * k), fg);
        else if (f.cursor_shape == 2) p->fillRect(QRect(r.x(), r.y(), 2 * k, r.height()), fg);
        else {
            p->fillRect(r, fg);
            p->setPen(rgb(c.bg));
            p->drawText(QPoint(r.x(), r.y() + ascent), QString::fromUtf8(c.text.data(), int(c.text.size())));
        }
    }
    p->restore();
    drawPictures(screen);
}

void CellView::paint(QPainter* p)
{
    // (The render thread: only the frame taken on the GUI thread, never Turbine itself.)
    if (!m_frame) return;
    if (m_vga) return paintVga(p);
    const turbine::Frame& f = *m_frame;
    const QRectF all = boundingRect();
    p->setRenderHint(QPainter::Antialiasing, false);
    p->setRenderHint(QPainter::TextAntialiasing, true);
    const int cols = f.cols, rows = f.rows;
    // The strip right of and below the grid: the desktop pattern's colour.
    if (!f.cells.empty()) p->fillRect(all, rgb(f.cells[0].bg));

    auto cellRect = [&](int x, int y, int w) { return QRectF(x * m_cw, y * m_ch, w * m_cw, m_ch); };
    // Backgrounds first, as runs.
    for (int y = 0; y < rows; ++y) {
        int x = 0;
        while (x < cols) {
            const auto& c = f.cells[size_t(y * cols + x)];
            const bool rev = c.flags & 8;
            const uint32_t bg = rev ? c.fg : c.bg;
            int x1 = x + 1;
            while (x1 < cols) {
                const auto& n = f.cells[size_t(y * cols + x1)];
                if (((n.flags & 8) ? n.fg : n.bg) != bg) break;
                ++x1;
            }
            p->fillRect(cellRect(x, y, x1 - x), rgb(bg));
            x = x1;
        }
    }
    // Then text, shapes and underlines. (The 0.001 px nudge keeps round
    // letters from landing exactly on half pixels at fractional scales.)
    p->save();
    p->translate(0.001, 0.001);
    for (int y = 0; y < rows; ++y) {
        int x = 0;
        while (x < cols) {
            const auto& c = f.cells[size_t(y * cols + x)];
            if (c.flags & 32) { ++x; continue; }
            const bool rev = c.flags & 8;
            const QColor fg = rgb(rev ? c.bg : c.fg), bg = rgb(rev ? c.fg : c.bg);
            const int w = (c.flags & 16) ? 2 : 1;
            const QRectF r = cellRect(x, y, w);
            const QString s = QString::fromUtf8(c.text.data(), int(c.text.size()));
            const char32_t ch = s.isEmpty() ? U' ' : s.toUcs4().value(0);
            if (ch != U' ' && !drawShape(p, ch, r, fg, bg)) {
                // Plain ASCII with the same style: one run (the font is
                // monospace and cells are its advance, so glyphs stay on cells).
                QString run = s;
                int x1 = x + 1;
                if (s.size() == 1 && s[0].unicode() < 0x80 && w == 1) {
                    while (x1 < cols) {
                        const auto& n = f.cells[size_t(y * cols + x1)];
                        if (n.fg != c.fg || n.bg != c.bg || n.flags != c.flags || n.text.size() != 1 || uint8_t(n.text.data()[0]) >= 0x80) break;
                        const char nc = n.text.data()[0];
                        if (nc == ' ' && x1 + 1 < cols && f.cells[size_t(y * cols + x1 + 1)].text.size() != 1) break;
                        run += QLatin1Char(nc);
                        ++x1;
                    }
                }
                const bool bold = c.flags & 1, italic = c.flags & 2;
                p->setFont(bold && italic ? m_boldItalic : bold ? m_bold : italic ? m_italic : m_font);
                p->setPen(fg);
                // (A symbol from a fallback font may be bigger than its cell
                // - ▶ poked above its row: moved into it, its size kept.)
                if (ch >= 0x80) drawFitted(p, run, QRectF(x * m_cw, y * m_ch, w * m_cw, m_ch), m_ascent);
                else p->drawText(QPointF(x * m_cw, y * m_ch + m_ascent), run);
                if (c.flags & 4) p->fillRect(QRectF(x * m_cw, y * m_ch + m_ch - std::max<qreal>(1, std::round(m_ch / 16)), (x1 - x) * m_cw, std::max<qreal>(1, std::round(m_ch / 16))), fg);
                x = x1;
                continue;
            }
            if (c.flags & 4) p->fillRect(QRectF(r.x(), r.bottom() - std::max<qreal>(1, std::round(m_ch / 16)), r.width(), std::max<qreal>(1, std::round(m_ch / 16))), fg);
            x += w;
        }
    }
    p->restore();
    drawPictures(p);
    // The cursor.
    if (f.cursor_shape >= 0 && f.cursor_x < cols && f.cursor_y < rows && hasActiveFocus() && (m_cursorOn || !f.cursor_blink)) {
        const auto& c = f.cells[size_t(f.cursor_y * cols + f.cursor_x)];
        const QColor fg = rgb(c.fg);
        const QRectF r = cellRect(f.cursor_x, f.cursor_y, (c.flags & 16) ? 2 : 1);
        if (f.cursor_shape == 0) p->fillRect(QRectF(r.x(), r.bottom() - std::max<qreal>(2, std::round(m_ch / 8)), r.width(), std::max<qreal>(2, std::round(m_ch / 8))), fg);
        else if (f.cursor_shape == 2) p->fillRect(QRectF(r.x(), r.y(), std::max<qreal>(2, std::round(m_cw / 6)), r.height()), fg);
        else {
            p->fillRect(r, fg);
            const QString s = QString::fromUtf8(c.text.data(), int(c.text.size()));
            p->setFont(m_font);
            p->setPen(rgb(c.bg));
            p->drawText(QPointF(r.x() + 0.001, r.y() + m_ascent + 0.001), s);
        }
    }
}

import QtQuick
import QtQuick.Window
import QtCore as QC
import GlobalMenu
import Turbine.Native

Window {
    id: win
    // 200 x 64 cells, but never more than most of the screen.
    width: Math.min(view.cellWidth * 200, Screen.desktopAvailableWidth > 0 ? Screen.desktopAvailableWidth * 0.9 : 1e9)
    height: Math.min(view.cellHeight * 64, Screen.desktopAvailableHeight > 0 ? Screen.desktopAvailableHeight * 0.9 : 1e9)
    visible: true
    color: "black"
    title: view.title

    // The window's size (in pixels), and whether it was maximized, come back
    // at the next start; until a size is saved, 200 × 64 cells as above.
    QC.Settings {
        id: windowPlace
        category: "window"
        location: QC.StandardPaths.writableLocation(QC.StandardPaths.AppConfigLocation) + "/window.ini"
        property int width: 0
        property int height: 0
        property bool maximized: false
        property bool restored: false
        function note() {
            if (!restored) return
            if (win.visibility === Window.Maximized || win.visibility === Window.FullScreen) maximized = true
            else if (win.visibility === Window.Windowed) { maximized = false; width = win.width; height = win.height }
        }
        Component.onCompleted: {
            if (width >= 320 && height >= 200) { win.width = width; win.height = height }
            if (maximized) win.showMaximized()
            restored = true
        }
    }
    onWidthChanged: windowPlace.note()
    onHeightChanged: windowPlace.note()
    onVisibilityChanged: windowPlace.note()

    // Turbine's menus in the desktop's global menu bar (hearth/arbor,
    // Plasma): the DOS menu bar stays in the window too.
    GlobalMenuBar {
        id: globalMenu
        window: win
        model: JSON.parse(view.menusJson)
        onTriggered: id => view.command(id)
    }
    // (The menu's address goes on the window's surface, which exists only
    // while the window is shown.)
    onVisibleChanged: if (visible) Qt.callLater(globalMenu.attach)

    Item {
        anchors.fill: parent
        // (A thousandth of a pixel down and right: text never lands exactly
        // on a half pixel at fractional scales.)
        anchors.topMargin: 0.001
        anchors.leftMargin: 0.001
        CellView {
            id: view
            anchors.fill: parent
            focus: true
        }
    }
}

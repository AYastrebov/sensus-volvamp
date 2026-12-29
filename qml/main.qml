// SPDX-License-Identifier: MIT
// VolvAmp. The unit has Qt 5.1: QtQuick 2.0 and ES5 JavaScript only, no QtQuick.Controls.
// The window covers the whole screen and is see-through; the kit's host/tile.cpp says which part of it is ours.
import QtQuick 2.0

Item {
    id: root
    width: 768
    height: 1024

    // set by the host
    property int placeX: 0
    property int placeY: 0
    property int placeWidth: 0
    property int placeHeight: 0
    property int banner: 0                  // the height above the place where the unit takes the touches: room for a title
    property int full: 0
    signal wantsFullScreen()

    // What the page tells the program: host/page.def. The skin itself is drawn by the program, over this page.
    signal touched(int what, int x, int y)  // 0 down, 1 moved, 2 up, 3 taken away
    signal keyed(int key)

    // The buttons beside the knob. Of some only the release arrives
    focus: true
    property int held: 0
    Keys.onPressed: { if (!event.isAutoRepeat) { held = event.key; keyed(event.key) } event.accepted = true }
    Keys.onReleased: { if (!event.isAutoRepeat) { if (held !== event.key) keyed(event.key); held = 0 } event.accepted = true }

    Rectangle {
        x: root.placeX; y: root.placeY - root.banner
        width: root.placeWidth; height: root.banner
        visible: root.banner > 0
        color: "#181818"
        Image { id: logo; x: 28; anchors.bottom: parent.bottom; anchors.bottomMargin: 14; source: "logo.png" }
        Text {
            anchors.left: logo.right; anchors.leftMargin: 20; anchors.verticalCenter: logo.verticalCenter
            text: "VolvAmp"; color: "#ffffff"; font.pixelSize: 44
        }
    }

    Rectangle {
        x: root.placeX; y: root.placeY
        width: root.placeWidth; height: root.placeHeight
        color: "#000000"
        clip: true

        MouseArea {
            id: skin
            objectName: "skin"
            width: parent.width
            height: parent.height - (root.full ? 0 : 84)
            onPressed: root.touched(0, root.placeX + mouse.x, root.placeY + mouse.y)
            onPositionChanged: if (pressed) root.touched(1, root.placeX + mouse.x, root.placeY + mouse.y)
            onReleased: root.touched(2, root.placeX + mouse.x, root.placeY + mouse.y)
            onCanceled: root.touched(3, 0, 0)
        }
        Button {
            objectName: "fullScreen"
            visible: !root.full
            anchors.horizontalCenter: parent.horizontalCenter
            y: parent.height - 78
            width: 340; height: 72
            label: "Full screen"
            onTapped: root.wantsFullScreen()
        }
    }
}

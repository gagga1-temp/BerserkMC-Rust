// SPDX-License-Identifier: Apache-2.0
import QtQuick 2.15
import QtQuick.Window 2.15
Item {
    id: frame
    property Window host
    anchors.fill: parent
    z: 10000
    // ===== Resize edges =====
    component Edge: MouseArea {
        property int edges
        hoverEnabled: true
        propagateComposedEvents: true
        cursorShape: {
            if (edges === (Qt.LeftEdge | Qt.TopEdge) || edges === (Qt.RightEdge | Qt.BottomEdge))
                return Qt.SizeFDiagCursor
            if (edges === (Qt.RightEdge | Qt.TopEdge) || edges === (Qt.LeftEdge | Qt.BottomEdge))
                return Qt.SizeBDiagCursor
            if (edges === Qt.LeftEdge || edges === Qt.RightEdge)
                return Qt.SizeHorCursor
            return Qt.SizeVerCursor
        }
        onPressed: if (frame.host.visibility !== Window.Maximized) frame.host.startSystemResize(edges)
    }
    Edge { width: 6; height: 6; anchors.left: parent.left;   anchors.top: parent.top;       edges: Qt.LeftEdge  | Qt.TopEdge }
    Edge { width: 6; height: 6; anchors.right: parent.right; anchors.top: parent.top;       edges: Qt.RightEdge | Qt.TopEdge }
    Edge { width: 6; height: 6; anchors.left: parent.left;   anchors.bottom: parent.bottom; edges: Qt.LeftEdge  | Qt.BottomEdge }
    Edge { width: 6; height: 6; anchors.right: parent.right; anchors.bottom: parent.bottom; edges: Qt.RightEdge | Qt.BottomEdge }
    Edge { height: 4; anchors.left: parent.left;   anchors.right: parent.right; anchors.top: parent.top;       anchors.leftMargin: 6; anchors.rightMargin: 6; edges: Qt.TopEdge }
    Edge { height: 4; anchors.left: parent.left;   anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.leftMargin: 6; anchors.rightMargin: 6; edges: Qt.BottomEdge }
    Edge { width: 4;  anchors.top: parent.top;     anchors.bottom: parent.bottom; anchors.left: parent.left;   anchors.topMargin: 6;  anchors.bottomMargin: 6; edges: Qt.LeftEdge }
    Edge { width: 4;  anchors.top: parent.top;     anchors.bottom: parent.bottom; anchors.right: parent.right; anchors.topMargin: 6;  anchors.bottomMargin: 6; edges: Qt.RightEdge }
}

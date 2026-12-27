// SPDX-License-Identifier: Apache-2.0
// Right-hand instance details + actions sidebar.

import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15

import BerserkMC.Ui 1.0

Rectangle {
    id: side
    property var instance: ({ name: "—", sub: "—", iconSource: "qrc:/icons/berserkmc/256x256/minecraft.png", playtime: "—", mods: 0 })
    property string instanceId: ""
    property bool   isRunning: false
    signal play()
    signal kill()
    signal openMods()
    signal openWorlds()
    signal openEdit()
    signal openFolder()
    signal openScreenshots()
    signal openNotes()
    signal duplicateRequested()
    signal exportRequested()
    signal renameRequested()
    signal deleteRequested()

    // Mode d'affichage selon la place réellement disponible : la hauteur, mais
    // aussi la largeur, car le panneau est redimensionnable par l'utilisateur.
    readonly property bool narrow:  width < 240
    readonly property bool compact: height < 640 || width < 320
    readonly property bool tight:   height < 520 || width < 220
    readonly property int  pad:      tight ? 12 : (compact ? 16 : 24)
    readonly property int  gap:      tight ? 8  : (compact ? 12 : 16)
    readonly property int  heroSize: tight ? 56 : (compact ? 84 : 112)

    color: Theme.bgSurface

    Rectangle {
        anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
        width: 1
        color: Theme.borderSubtle
    }

    Flickable {
        id: scroller
        anchors.fill: parent
        clip: true
        contentWidth: width
        contentHeight: content.implicitHeight + side.pad * 2
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        ColumnLayout {
            id: content
            x: side.pad; y: side.pad
            width: scroller.width - side.pad * 2
            spacing: side.gap

        // ===== Hero =====
        Column {
            Layout.fillWidth: true
            spacing: side.gap

            // Icon tile.
            Item {
                anchors.horizontalCenter: parent.horizontalCenter
                implicitWidth: side.heroSize
                implicitHeight: side.heroSize

                Rectangle {
                    anchors.fill: parent
                    radius: Theme.radiusLg
                    color: Theme.bgElevated
                    border.color: Theme.borderSubtle
                    border.width: 1
                }
                Image {
                    anchors.centerIn: parent
                    source: side.instance.iconSource || "qrc:/icons/berserkmc/256x256/minecraft.png"
                    sourceSize.width: 200; sourceSize.height: 200
                    width: side.heroSize * 0.75; height: width
                    fillMode: Image.PreserveAspectFit
                    smooth: true
                }
            }

            Text {
                width: parent.width
                text: side.instance.name
                color: Theme.textPrimary
                font.family: Theme.fontBody
                font.pointSize: side.tight ? 12 : 15
                font.weight: Font.Bold
                font.letterSpacing: -0.2
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
            }
            Text {
                width: parent.width
                text: side.instance.sub
                color: Theme.textDim
                font.family: Theme.fontBody
                font.pointSize: side.tight ? 8 : 9
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
            }
        }

        // ===== Play row =====
        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            Rectangle {
                id: playBtn
                Layout.fillWidth: true
                implicitHeight: 52
                radius: Theme.radiusMd
                color: side.isRunning
                    ? (playHover.containsMouse ? Theme.accentRed : Qt.rgba(1, 0.36, 0.36, 0.18))
                    : (playHover.containsMouse ? Theme.accent : Theme.accentSoft)
                border.color: side.isRunning ? Qt.rgba(1, 0.36, 0.36, 0.4) : Theme.accentRing
                border.width: 1
                Behavior on color        { ColorAnimation { duration: Theme.durFast } }
                Behavior on border.color { ColorAnimation { duration: Theme.durFast } }
                scale: playHover.pressed ? 0.97 : 1
                Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }

                Row {
                    anchors.centerIn: parent
                    spacing: 8
                    Icon {
                        name: side.isRunning ? "trash" : "play"
                        color: {
                            if (side.isRunning) return playHover.containsMouse ? "white" : "#ff8888"
                            return playHover.containsMouse ? "white" : Theme.accentStrong
                        }
                        size: 16
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Text {
                        text: side.isRunning ? qsTr("Arrêter") : qsTr("Jouer")
                        color: {
                            if (side.isRunning) return playHover.containsMouse ? "white" : "#ff8888"
                            return playHover.containsMouse ? "white" : Theme.accentStrong
                        }
                        font.family: Theme.fontBody
                        font.pointSize: 11
                        font.weight: Font.Bold
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
                MouseArea {
                    id: playHover
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: side.isRunning ? side.kill() : side.play()
                }
            }
        }

        // ===== Stats =====
        RowLayout {
            Layout.fillWidth: true
            visible: !side.tight      // an invisible item is ignored by the layout
            spacing: 6
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 56
                radius: Theme.radiusMd
                color: Theme.bgElevated
                border.color: Theme.borderSubtle
                border.width: 1
                Column {
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 2
                    Text {
                        text: qsTr("JOUÉ")
                        color: Theme.textDim
                        font.family: Theme.fontBody
                        font.pointSize: 8
                        font.letterSpacing: 0.5
                    }
                    Text {
                        text: side.instance.playtime
                        color: Theme.textPrimary
                        font.family: Theme.fontBody
                        font.pointSize: 12
                        font.weight: Font.DemiBold
                    }
                }
            }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 56
                radius: Theme.radiusMd
                color: Theme.bgElevated
                border.color: Theme.borderSubtle
                border.width: 1
                Column {
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 2
                    Text {
                        text: qsTr("MODS")
                        color: Theme.textDim
                        font.family: Theme.fontBody
                        font.pointSize: 8
                        font.letterSpacing: 0.5
                    }
                    Text {
                        text: side.instance.mods
                        color: Theme.textPrimary
                        font.family: Theme.fontBody
                        font.pointSize: 12
                        font.weight: Font.DemiBold
                    }
                }
            }
        }

        // ===== Actions grid =====
        GridLayout {
            Layout.fillWidth: true
            columns: side.narrow ? 1 : 2
            columnSpacing: 6
            rowSpacing: 6

            IconButton { Layout.fillWidth: true; variant: "filled"; iconName: "mods";    text: qsTr("Mods");    onClicked: side.openMods() }
            IconButton { Layout.fillWidth: true; variant: "filled"; iconName: "worlds";  text: qsTr("Mondes");  onClicked: side.openWorlds() }
            IconButton { Layout.fillWidth: true; variant: "filled"; iconName: "pencil";  text: qsTr("Éditer"); onClicked: side.openEdit() }
            IconButton { Layout.fillWidth: true; variant: "filled"; iconName: "folder";  text: qsTr("Dossier"); onClicked: side.openFolder() }
        }

        // ===== Expandable "Plus d'actions" =====
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: morePane.contentY + (moreOpen ? more.implicitHeight : 0) + 40
            radius: Theme.radiusMd
            color: Theme.bgElevated
            border.color: Theme.borderSubtle
            border.width: 1
            clip: true

            property bool moreOpen: false
            id: morePane

            property real contentY: 0

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 0
                spacing: 0

                IconButton {
                    Layout.fillWidth: true
                    variant: "ghost"
                    iconName: "dots-h"
                    text: morePane.moreOpen ? qsTr("Replier") : qsTr("Plus d'actions")
                    onClicked: morePane.moreOpen = !morePane.moreOpen
                }

                GridLayout {
                    id: more
                    Layout.fillWidth: true
                    visible: morePane.moreOpen
                    columns: side.narrow ? 1 : 2
                    columnSpacing: 0
                    rowSpacing: 0
                    IconButton { Layout.fillWidth: true; variant: "ghost";  iconName: "camera"; text: qsTr("Screenshots"); onClicked: side.openScreenshots() }
                    IconButton { Layout.fillWidth: true; variant: "ghost";  iconName: "note";   text: qsTr("Notes");       onClicked: side.openNotes() }
                    IconButton { Layout.fillWidth: true; variant: "ghost";  enabled: !App.installingProject; iconName: "copy";   text: qsTr("Dupliquer");   onClicked: side.duplicateRequested() }
                    IconButton { Layout.fillWidth: true; variant: "ghost";  iconName: "upload"; text: qsTr("Exporter");    onClicked: side.exportRequested() }
                    IconButton { Layout.fillWidth: true; variant: "ghost";  iconName: "pencil"; text: qsTr("Renommer");   onClicked: side.renameRequested() }
                    IconButton { Layout.fillWidth: true; variant: "danger"; iconName: "trash";  text: qsTr("Supprimer");   onClicked: side.deleteRequested() }
                }
            }

            Behavior on implicitHeight { NumberAnimation { duration: Theme.durMd; easing.type: Easing.OutCubic } }
        }

        Item { Layout.fillHeight: true }
        }
    }
}

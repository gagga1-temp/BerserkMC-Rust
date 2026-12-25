// SPDX-License-Identifier: Apache-2.0
// Unified settings view — flat layout, no fancy QML components. Sections share
// the same two-column pattern (label/desc on the left, control on the right).

import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15

import BerserkMC.Ui 1.0
import "../components"

Rectangle {
    id: page
    color: Theme.bgBase

    readonly property string viewTitle: "RÉGLAGES"
    signal back()

    // ===== Bridge-backed settings =====
    property string javaPath: ""
    function tr(s) { return s }
    property real   maxRam:   1024
    property bool   animations: true
    property bool   closeOnLaunch: false
    property bool   showConsoleOnStart: false
    property bool   showOfflineNameDialog: false
    property int    accentIndex: 0
    property string launcherRoot: ""
    readonly property var accents: [
        { name: "Vert Berserk", hex: "#36c054" },
        { name: "Bleu",         hex: "#3399ff" },
        { name: "Violet",       hex: "#a755e8" },
        { name: "Rouge",        hex: "#e35858" },
        { name: "Orange",       hex: "#f6a623" }
    ]

    // Load persisted values once, before any onChanged handler can fire.
    property bool _ready: false
    function applyAnimationSpeed() {
        if (page.animations) {
            Theme.durFast = 140
            Theme.durMd   = 220
            Theme.durSlow = 400
        } else {
            Theme.durFast = 0
            Theme.durMd   = 0
            Theme.durSlow = 0
        }
    }
    Component.onCompleted: {
        if (typeof App !== "undefined") {
            page.javaPath           = App.getSetting("JavaPath", "")
            page.maxRam             = parseInt(App.getSetting("MaxMemAlloc", 1024))
            page.closeOnLaunch      = App.getSetting("AutoCloseConsole", false) === true
                                   || App.getSetting("AutoCloseConsole", false) === "true"
            page.showConsoleOnStart = App.getSetting("ShowConsole", false) === true
                                   || App.getSetting("ShowConsole", false) === "true"
            page.showOfflineNameDialog = App.getSetting("ShowOfflineNameDialog", false) === true
                                   || App.getSetting("ShowOfflineNameDialog", false) === "true"
            page.animations         = App.getSetting("Animations", true) !== false
            page.launcherRoot       = App.launcherRoot()
            // Restore accent
            var savedAccent = App.getSetting("AccentHex", "")
            if (savedAccent && savedAccent.length) {
                for (var i = 0; i < page.accents.length; ++i) {
                    if (page.accents[i].hex === savedAccent) { page.accentIndex = i; break }
                }
                Theme.setAccent(savedAccent)
            }
        }
        page._ready = true
        page.applyAnimationSpeed()
    }

    // Persist on every change (debounced just by event coalescing).
    onJavaPathChanged:            if (_ready && typeof App !== "undefined") App.setSetting("JavaPath", javaPath)
    onMaxRamChanged:              if (_ready && typeof App !== "undefined") App.setSetting("MaxMemAlloc", Math.round(maxRam))
    onCloseOnLaunchChanged:       if (_ready && typeof App !== "undefined") App.setSetting("AutoCloseConsole", closeOnLaunch)
    onShowConsoleOnStartChanged:  if (_ready && typeof App !== "undefined") App.setSetting("ShowConsole", showConsoleOnStart)
    onShowOfflineNameDialogChanged: if (_ready && typeof App !== "undefined") App.setSetting("ShowOfflineNameDialog", showOfflineNameDialog)
    onAnimationsChanged: {
        if (!_ready) return
        page.applyAnimationSpeed()
        if (typeof App !== "undefined") App.setSetting("Animations", animations)
    }
    onAccentIndexChanged: {
        if (!_ready) return
        var hex = accents[accentIndex].hex
        Theme.setAccent(hex)
        if (typeof App !== "undefined") App.setSetting("AccentHex", hex)
    }

    // Bumped whenever a Java install finishes so the rows re-check
    // App.javaIsInstalled(...).
    property int javaInstallTick: 0
    function isJavaInstalled(v) {
        javaInstallTick; // touch the property so binding refreshes
        return typeof App !== "undefined" && App.javaIsInstalled(v)
    }
    Connections {
        target: typeof App !== "undefined" ? App : null
        function onNotification(kind, message) {
            if ((kind === "ok" || kind === "error") && message.indexOf("Java") >= 0)
                page.javaInstallTick++
        }
    }
    readonly property var javaMatrix: [
        { v: 8,  label: page.tr("Java 8"),  hint: page.tr("Minecraft 1.5 – 1.16") },
        { v: 17, label: page.tr("Java 17"), hint: page.tr("Minecraft 1.17 – 1.20.4") },
        { v: 21, label: page.tr("Java 21"), hint: page.tr("Minecraft 1.20.5 – 1.21.x") },
        { v: 25, label: page.tr("Java 25"), hint: page.tr("Minecraft 26.x") }
    ]

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        PageHeader {
            Layout.fillWidth: true
            iconName: "gear"
            title: page.tr("Réglages")
            subtitle: page.tr("Java, apparence, comportement")
            onBack: page.back()
        }

        // ===== Scrollable body =====
        ScrollView {
            id: scroll
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true

            ColumnLayout {
                width: scroll.availableWidth
                spacing: 28

                Item { implicitHeight: 4 }

                // ----- JAVA -----
                ColumnLayout {
                    Layout.leftMargin: 36
                    Layout.rightMargin: 36
                    Layout.fillWidth: true
                    spacing: 14

                    // Section header
                    Column {
                        Layout.fillWidth: true
                        spacing: 4
                        Row {
                            spacing: 10
                            Rectangle { width: 8; height: 8; radius: 4; color: Theme.accentStrong; anchors.verticalCenter: parent.verticalCenter }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: page.tr("JAVA")
                                color: Theme.textPrimary
                                font.family: Theme.fontBody
                                font.pointSize: 12
                                font.letterSpacing: 1.2
                                font.weight: Font.Bold
                            }
                        }
                        Text {
                            text: page.tr("Configure le runtime utilisé pour lancer Minecraft.")
                            color: Theme.textDim
                            font.family: Theme.fontBody
                            font.pointSize: 10
                        }
                    }

                    // Row: JDK path
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 16
                        Column {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: page.tr("Chemin du JDK"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 11; font.weight: Font.DemiBold }
                            Text { text: page.tr("Vide = sélection et installation automatiques."); color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                        }
                        Row {
                            spacing: 6
                            Rectangle {
                                width: 340; height: 36
                                radius: Theme.radiusMd
                                color: Theme.bgInput
                                border.color: Theme.borderSubtle
                                border.width: 1
                                TextField {
                                    anchors.fill: parent
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 12
                                    text: page.javaPath
                                    color: Theme.textPrimary
                                    font.family: Theme.fontMono
                                    font.pointSize: 9
                                    background: null
                                    verticalAlignment: TextInput.AlignVCenter
                                    onTextChanged: page.javaPath = text
                                }
                            }
                            IconButton {
                                variant: "filled"
                                iconName: "folder"
                                dense: true
                                onClicked: {
                                    if (typeof App === "undefined") return
                                    var p = App.browseForJava()
                                    if (p && p.length) page.javaPath = p
                                }
                            }
                        }
                    }

                    // Row: RAM slider
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 16
                        Column {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: page.tr("RAM maximale"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 11; font.weight: Font.DemiBold }
                            Text { text: page.tr("Mémoire allouée à Minecraft"); color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                        }
                        Row {
                            spacing: 12
                            Slider {
                                from: 512
                                to: Math.max(4096, (typeof App !== "undefined" ? App.systemRamMB() : 16384))
                                stepSize: 256
                                value: page.maxRam
                                onMoved: page.maxRam = value
                                implicitWidth: 220
                                background: Rectangle {
                                    x: parent.leftPadding
                                    y: parent.topPadding + parent.availableHeight/2 - 2
                                    width: parent.availableWidth
                                    height: 4
                                    radius: 2
                                    color: Theme.bgInput
                                    Rectangle {
                                        width: parent.parent.visualPosition * parent.width
                                        height: parent.height
                                        radius: 2
                                        color: Theme.accentStrong
                                    }
                                }
                                handle: Rectangle {
                                    x: parent.leftPadding + parent.visualPosition * (parent.availableWidth - width)
                                    y: parent.topPadding + parent.availableHeight/2 - height/2
                                    width: 16; height: 16
                                    radius: 8
                                    color: Theme.accentStrong
                                    border.color: Theme.bgBase
                                    border.width: 2
                                }
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: page.maxRam + " Mo"
                                color: Theme.textMuted
                                font.family: Theme.fontMono
                                font.pointSize: 10
                                width: 70
                                horizontalAlignment: Text.AlignRight
                            }
                        }
                    }

                    // Java auto-install matrix
                    Column {
                        Layout.fillWidth: true
                        spacing: 4
                        Text { text: page.tr("Installation automatique"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 11; font.weight: Font.DemiBold }
                        Text { text: page.tr("Installe Adoptium Temurin dans le dossier Java géré par le lanceur.")
                              color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                    }
                    Column {
                        Layout.fillWidth: true
                        spacing: 6
                        Repeater {
                            model: page.javaMatrix
                            delegate: Rectangle {
                                width: parent.width
                                implicitHeight: 60
                                radius: Theme.radiusMd
                                color: Theme.bgSurface
                                border.color: Theme.borderSubtle
                                border.width: 1
                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 14
                                    anchors.rightMargin: 12
                                    spacing: 12
                                    // Status dot
                                    Rectangle {
                                        implicitWidth: 10; implicitHeight: 10
                                        radius: 5
                                        color: page.isJavaInstalled(modelData.v)
                                            ? Theme.accentStrong
                                            : Theme.textDim
                                    }
                                    Column {
                                        Layout.fillWidth: true
                                        spacing: 2
                                        Text { text: modelData.label; color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 11; font.weight: Font.DemiBold }
                                        Text {
                                            text: page.isJavaInstalled(modelData.v)
                                                ? page.tr("Installé · ") + (App.javaPathFor(modelData.v) || "")
                                                : modelData.hint
                                            color: Theme.textDim
                                            font.family: Theme.fontBody
                                            font.pointSize: 9
                                            elide: Text.ElideMiddle
                                            width: parent.width
                                        }
                                    }
                                    IconButton {
                                        variant: page.isJavaInstalled(modelData.v) ? "filled" : "primary"
                                        iconName: "plus"
                                        text: page.isJavaInstalled(modelData.v)
                                            ? page.tr("Réinstaller")
                                            : page.tr("Installer")
                                        onClicked: if (typeof App !== "undefined") App.installJava(modelData.v)
                                    }
                                }
                            }
                        }
                    }

                    Rectangle { Layout.fillWidth: true; height: 1; color: Theme.borderSubtle; Layout.topMargin: 12 }
                }

                // ----- APPARENCE -----
                ColumnLayout {
                    Layout.leftMargin: 36
                    Layout.rightMargin: 36
                    Layout.fillWidth: true
                    spacing: 14

                    Column {
                        Layout.fillWidth: true
                        spacing: 4
                        Row {
                            spacing: 10
                            Rectangle { width: 8; height: 8; radius: 4; color: Theme.accentStrong; anchors.verticalCenter: parent.verticalCenter }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: page.tr("APPARENCE"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 12; font.letterSpacing: 1.2; font.weight: Font.Bold }
                        }
                        Text { text: page.tr("Thème global et accent."); color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                    }

                    // Accent swatches
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 16
                        Column {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: page.tr("Couleur d'accent"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 11; font.weight: Font.DemiBold }
                            Text { text: page.tr("Boutons, focus, sélections"); color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                        }
                        Row {
                            spacing: 8
                            Repeater {
                                model: page.accents
                                delegate: Rectangle {
                                    implicitWidth: 28; implicitHeight: 28
                                    radius: 14
                                    color: modelData.hex
                                    border.color: page.accentIndex === index ? Theme.textPrimary : "transparent"
                                    border.width: 2
                                    scale: swatchHover.containsMouse ? 1.12 : 1.0
                                    Behavior on scale { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                                    MouseArea {
                                        id: swatchHover
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: page.accentIndex = index
                                        ToolTip.text: modelData.name
                                        ToolTip.visible: containsMouse
                                        ToolTip.delay: 400
                                    }
                                }
                            }
                        }
                    }

                    // Animations toggle
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 16
                        Column {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: page.tr("Animations"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 11; font.weight: Font.DemiBold }
                            Text { text: page.tr("Désactiver pour des machines plus lentes"); color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                        }
                        Rectangle {
                            implicitWidth: 40; implicitHeight: 22
                            radius: 11
                            color: page.animations ? Theme.accent : Theme.bgInput
                            Behavior on color { ColorAnimation { duration: Theme.durFast } }
                            Rectangle {
                                x: page.animations ? parent.width - width - 3 : 3
                                y: 3
                                width: 16; height: 16
                                radius: 8
                                color: page.animations ? "white" : Theme.textMuted
                                Behavior on x { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                            }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: page.animations = !page.animations }
                        }
                    }

                    Rectangle { Layout.fillWidth: true; height: 1; color: Theme.borderSubtle; Layout.topMargin: 12 }
                }

                // ----- COMPORTEMENT -----
                ColumnLayout {
                    Layout.leftMargin: 36
                    Layout.rightMargin: 36
                    Layout.fillWidth: true
                    spacing: 14

                    Column {
                        Layout.fillWidth: true
                        spacing: 4
                        Row {
                            spacing: 10
                            Rectangle { width: 8; height: 8; radius: 4; color: Theme.accentStrong; anchors.verticalCenter: parent.verticalCenter }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: page.tr("COMPORTEMENT"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 12; font.letterSpacing: 1.2; font.weight: Font.Bold }
                        }
                        Text { text: page.tr("Lancement et fenêtre du jeu."); color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 16
                        Column {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: page.tr("Fermer le launcher au lancement de Minecraft"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 11; font.weight: Font.DemiBold }
                            Text { text: page.tr("Économise la RAM pendant que tu joues"); color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                        }
                        Rectangle {
                            implicitWidth: 40; implicitHeight: 22
                            radius: 11
                            color: page.closeOnLaunch ? Theme.accent : Theme.bgInput
                            Behavior on color { ColorAnimation { duration: Theme.durFast } }
                            Rectangle {
                                x: page.closeOnLaunch ? parent.width - width - 3 : 3
                                y: 3
                                width: 16; height: 16
                                radius: 8
                                color: page.closeOnLaunch ? "white" : Theme.textMuted
                                Behavior on x { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                            }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: page.closeOnLaunch = !page.closeOnLaunch }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 16
                        Column {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: page.tr("Afficher la console au démarrage"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 11; font.weight: Font.DemiBold }
                            Text { text: page.tr("Pour debug les crashes"); color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                        }
                        Rectangle {
                            implicitWidth: 40; implicitHeight: 22
                            radius: 11
                            color: page.showConsoleOnStart ? Theme.accent : Theme.bgInput
                            Behavior on color { ColorAnimation { duration: Theme.durFast } }
                            Rectangle {
                                x: page.showConsoleOnStart ? parent.width - width - 3 : 3
                                y: 3
                                width: 16; height: 16
                                radius: 8
                                color: page.showConsoleOnStart ? "white" : Theme.textMuted
                                Behavior on x { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                            }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: page.showConsoleOnStart = !page.showConsoleOnStart }
                        }
                    }

                    // Window size selector
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 16
                        Column {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: page.tr("Taille de la fenêtre Minecraft"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 11; font.weight: Font.DemiBold }
                            Text { text: page.tr("Définit la résolution de départ du jeu"); color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                        }
                        ComboBox {
                            id: sizeCombo
                            implicitWidth: 180
                            model: [
                                page.tr("854 × 480"),
                                page.tr("1280 × 720"),
                                page.tr("1920 × 1080"),
                                page.tr("Plein écran")
                            ]
                            property var presets: [
                                { w: 854,  h: 480,  max: false },
                                { w: 1280, h: 720,  max: false },
                                { w: 1920, h: 1080, max: false },
                                { w: 0,    h: 0,    max: true  }
                            ]
                            background: Rectangle {
                                implicitHeight: 36
                                radius: Theme.radiusMd
                                color: sizeCombo.activeFocus ? Theme.bgInputOff : Theme.bgInput
                                border.color: sizeCombo.activeFocus ? Theme.accentRing : Theme.borderSubtle
                                border.width: 1
                            }
                            contentItem: Text {
                                leftPadding: 12
                                text: sizeCombo.displayText
                                color: Theme.textPrimary
                                font.family: Theme.fontBody
                                font.pointSize: 11
                                verticalAlignment: Text.AlignVCenter
                            }
                            onActivated: {
                                if (!page._ready || typeof App === "undefined") return
                                var p = presets[index]
                                App.setSetting("LaunchMaximized", p.max)
                                if (!p.max) {
                                    App.setSetting("MinecraftWinWidth",  p.w)
                                    App.setSetting("MinecraftWinHeight", p.h)
                                }
                            }
                            Component.onCompleted: {
                                if (typeof App === "undefined") return
                                var isMax = App.getSetting("LaunchMaximized", false) === true
                                if (isMax) { sizeCombo.currentIndex = 3; return }
                                var w = parseInt(App.getSetting("MinecraftWinWidth", 854))
                                for (var i = 0; i < 3; ++i) {
                                    if (presets[i].w === w) { sizeCombo.currentIndex = i; return }
                                }
                                sizeCombo.currentIndex = 0
                            }
                        }
                    }

                    Rectangle { Layout.fillWidth: true; height: 1; color: Theme.borderSubtle; Layout.topMargin: 12 }
                }

                // ----- DEBUG -----
                ColumnLayout {
                    Layout.leftMargin: 36
                    Layout.rightMargin: 36
                    Layout.fillWidth: true
                    spacing: 14

                    Column {
                        Layout.fillWidth: true
                        spacing: 4
                        Row {
                            spacing: 10
                            Rectangle { width: 8; height: 8; radius: 4; color: Theme.accentStrong; anchors.verticalCenter: parent.verticalCenter }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: page.tr("DEBUG"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 12; font.letterSpacing: 1.2; font.weight: Font.Bold }
                        }
                        Text { text: page.tr("Options de test — à laisser désactivées en usage normal."); color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                    }

                    // Show the offline player-name dialog at launch?
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 16
                        Column {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: page.tr("Afficher la fenêtre du nom de joueur hors ligne"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 11; font.weight: Font.DemiBold }
                            Text {
                                Layout.fillWidth: true
                                width: parent.width
                                wrapMode: Text.WordWrap
                                text: page.tr("Si décoché, le lancement hors ligne utilise directement le dernier nom mémorisé.")
                                color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10
                            }
                        }
                        Rectangle {
                            implicitWidth: 40; implicitHeight: 22
                            radius: 11
                            color: page.showOfflineNameDialog ? Theme.accent : Theme.bgInput
                            Behavior on color { ColorAnimation { duration: Theme.durFast } }
                            Rectangle {
                                x: page.showOfflineNameDialog ? parent.width - width - 3 : 3
                                y: 3
                                width: 16; height: 16
                                radius: 8
                                color: page.showOfflineNameDialog ? "white" : Theme.textMuted
                                Behavior on x { NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                            }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: page.showOfflineNameDialog = !page.showOfflineNameDialog }
                        }
                    }

                    // Open the dialog right now (no launch needed).
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 16
                        Column {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: page.tr("Tester la fenêtre maintenant"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 11; font.weight: Font.DemiBold }
                            Text { text: page.tr("Ouvre immédiatement la fenêtre de saisie du nom hors ligne"); color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                        }
                        IconButton {
                            variant: "filled"
                            text: page.tr("Ouvrir")
                            onClicked: if (typeof App !== "undefined") App.showOfflineNameDialog()
                        }
                    }

                    Rectangle { Layout.fillWidth: true; height: 1; color: Theme.borderSubtle; Layout.topMargin: 12 }
                }

                // ----- À PROPOS -----
                ColumnLayout {
                    Layout.leftMargin: 36
                    Layout.rightMargin: 36
                    Layout.fillWidth: true
                    spacing: 14

                    Column {
                        Layout.fillWidth: true
                        spacing: 4
                        Row {
                            spacing: 10
                            Rectangle { width: 8; height: 8; radius: 4; color: Theme.accentStrong; anchors.verticalCenter: parent.verticalCenter }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: page.tr("À PROPOS"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 12; font.letterSpacing: 1.2; font.weight: Font.Bold }
                        }
                        Text { text: page.tr("Infos build."); color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 16
                        Column {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: page.tr("Version"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 11; font.weight: Font.DemiBold }
                            Text { text: page.tr("BerserkMC %1").arg(App.launcherVersion()); color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                        }
                        IconButton {
                            variant: "filled"
                            text: page.tr("Voir le changelog")
                            onClicked: if (typeof App !== "undefined") App.openChangelog()
                        }
                    }

                    RowLayout {
                        visible: Qt.platform.os === "windows"
                        Layout.fillWidth: true
                        spacing: 16
                        Column {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: page.tr("Mises à jour"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 11; font.weight: Font.DemiBold }
                            Text { text: page.tr("Télécharge et installe la dernière version depuis GitHub"); color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                        }
                        IconButton {
                            variant: "filled"
                            text: page.tr("Vérifier les mises à jour")
                            onClicked: if (typeof App !== "undefined") App.checkForUpdates()
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 16
                        Column {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: page.tr("Dossier de données"); color: Theme.textPrimary; font.family: Theme.fontBody; font.pointSize: 11; font.weight: Font.DemiBold }
                            Text { text: page.launcherRoot || "—"; color: Theme.textDim; font.family: Theme.fontBody; font.pointSize: 10 }
                        }
                        IconButton {
                            variant: "filled"
                            iconName: "folder"
                            text: page.tr("Ouvrir")
                            onClicked: if (typeof App !== "undefined") App.openFolder("launcher")
                        }
                    }
                }

                Item { Layout.fillHeight: true; implicitHeight: 32 }
            }
        }
    }
}

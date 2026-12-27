// SPDX-License-Identifier: Apache-2.0
// BerserkMC root QML window. Frameless shell + StackView routing across views.

import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15
import QtQuick.Window 2.15

import BerserkMC.Ui 1.0

import "components"
import "views"

ApplicationWindow {
    id: root
    LayoutMirroring.enabled: App.language === "ar"
    LayoutMirroring.childrenInherit: true
    width: 1100
    height: 700
    minimumWidth: 720
    minimumHeight: 480
    visible: true
    title: "BerserkMC"
    color: Theme.bgBase
    flags: Qt.Window | Qt.FramelessWindowHint | Qt.WindowSystemMenuHint
          | Qt.WindowMinMaxButtonsHint | Qt.WindowCloseButtonHint

    // Quit-on-last-window-closed is disabled in C++ (Application.cpp) and this
    // QML shell is not wired to the legacy Widgets close path, so without this
    // the process would keep running after the window is closed. Quitting here
    // only ends the launcher; a running Minecraft process is spawn-detached and
    // keeps going.
    onClosing: Qt.quit()

    // Bridge-backed state. `App` is set as a context property from
    // Application::showQmlMainWindow().
    readonly property bool   hasAccount:  typeof App !== "undefined" && App.hasAccount
    readonly property string playerName:  typeof App !== "undefined" && App.defaultPlayer.length ? App.defaultPlayer : "Player"
    readonly property string accountKind: typeof App !== "undefined" && App.defaultKind.length ? App.defaultKind : "Offline"

    // The titlebar's subtitle reflects the current view for orientation. It is
    // filled in by the StackView's onCurrentItemChanged below, so it starts
    // empty rather than showing a placeholder.
    property string currentSection: ""

    Rectangle {
        anchors.fill: parent
        color: Theme.bgBase
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        Titlebar {
            id: titlebar
            Layout.fillWidth: true
            subtitle: qsTr(root.currentSection)
            window: root
        }

        Rectangle {
            id: installBar
            Layout.fillWidth: true
            implicitHeight: 56
            visible: App.installingProject
            color: Theme.bgElevated
            property var info: App.installation
            property real fraction: info.fraction || 0
            property double now: Date.now()
            property double measured: 0
            onFractionChanged: measured = Date.now()
            Timer { interval: 1000; repeat: true; running: installBar.visible; triggeredOnStart: true; onTriggered: installBar.now = Date.now() }
            RowLayout {
                anchors.fill: parent
                anchors.margins: 10
                spacing: 14
                ColumnLayout {
                    Layout.fillWidth: true
                    Text {
                        Layout.fillWidth: true
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        color: Theme.textPrimary
                        text: (installBar.info.title || "") + " · " + (installBar.info.step || "")
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 5
                        radius: 2
                        color: Theme.bgBase
                        Rectangle { height: parent.height; width: parent.width * installBar.fraction; radius: 2; color: Theme.accentStrong }
                    }
                }
                Text {
                    color: Theme.textPrimary
                    text: {
                        var p = installBar.fraction
                        var elapsed = (installBar.measured - installBar.info.started)/1000
                        var queue = installBar.info.queued
                        var eta = qsTr("Calcul du temps restant…")
                        var s = p > 0 ? Math.ceil(elapsed/p - (installBar.now-installBar.info.started)/1000) : 0
                        if (s > 0 && elapsed >= 0.5) {
                            eta = qsTr("Reste ≈ ") + (s >= 60 ? Math.floor(s/60) + " min " : "") + s%60 + " s"
                        }
                        return Math.floor(p*100) + " % · " + eta + (queue ? qsTr(" · %1 en attente").arg(queue) : "")
                    }
                }
                IconButton { text: qsTr("Annuler"); dense: true; onClicked: App.cancelProject() }
            }
        }

        StackView {
            id: stack
            Layout.fillWidth: true
            Layout.fillHeight: true
            initialItem: root.hasAccount ? libraryComp : welcomeComp

            // React when the bridge's first account arrives — replace Welcome
            // with Library at runtime.
            Connections {
                target: typeof App !== "undefined" ? App : null
                function onAccountsChanged() {
                    if (root.hasAccount && stack.currentItem && stack.currentItem.toString().indexOf("Welcome") >= 0) {
                        stack.replace(libraryComp)
                    }
                }
            }

            // Push (forward) — new view slides in from the right
            pushEnter: Transition {
                ParallelAnimation {
                    NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.durMd; easing.type: Easing.OutCubic }
                    NumberAnimation { property: "x"; from: 30; to: 0; duration: Theme.durMd; easing.type: Easing.OutCubic }
                }
            }
            pushExit: Transition {
                NumberAnimation { property: "opacity"; from: 1; to: 0; duration: Theme.durFast }
            }
            // Pop (back) — restore the previous view; left exit slides
            popEnter: Transition {
                ParallelAnimation {
                    NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.durMd; easing.type: Easing.OutCubic }
                    NumberAnimation { property: "x"; from: -30; to: 0; duration: Theme.durMd; easing.type: Easing.OutCubic }
                }
            }
            popExit: Transition {
                ParallelAnimation {
                    NumberAnimation { property: "opacity"; from: 1; to: 0; duration: Theme.durFast }
                    NumberAnimation { property: "x"; from: 0; to: 30; duration: Theme.durFast }
                }
            }
            replaceEnter: Transition {
                ParallelAnimation {
                    NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.durMd; easing.type: Easing.OutCubic }
                    NumberAnimation { property: "x"; from: 30; to: 0; duration: Theme.durMd; easing.type: Easing.OutCubic }
                }
            }
            replaceExit: Transition {
                NumberAnimation { property: "opacity"; from: 1; to: 0; duration: Theme.durFast }
            }
        }
    }

    Component {
        id: welcomeComp
        WelcomeView {
            onOfflineAccountCreated: function(name, skinKey, skinVariant, maxRam) {
                if (typeof App !== "undefined") {
                    if (maxRam !== undefined && maxRam > 0)
                        App.setSetting("MaxMemAlloc", maxRam)
                    App.createOfflineAccount(name, skinKey, skinVariant)
                }
            }
        }
    }

    Component {
        id: libraryComp
        LibraryView {
            playerName:  root.playerName
            accountKind: root.accountKind
            onAccountsRequested:    stack.push(accountsComp)
            onSkinsRequested:       stack.push(skinsComp)
            onSettingsRequested:    stack.push(settingsComp)
            onNewInstanceRequested: stack.push(newInstanceComp)
            onFoldersRequested: {
                if (typeof App !== "undefined") App.openFolder("launcher")
            }
        }
    }

    Component {
        id: accountsComp
        AccountsView { onBack: stack.pop() }
    }

    Component {
        id: skinsComp
        SkinsView { onBack: stack.pop() }
    }

    Component {
        id: newInstanceComp
        NewInstanceView {
            onBack: stack.pop()
            onCreated: function(name, version, loader) {
                if (typeof App !== "undefined")
                    App.createVanillaInstance(name, version, loader)
                stack.pop()
            }
        }
    }

    Component {
        id: settingsComp
        SettingsView { onBack: stack.pop() }
    }



    // Each view exposes `viewTitle` so the titlebar always reflects the
    // active screen without us hard-coding names here.
    Connections {
        target: stack
        function onCurrentItemChanged() {
            var item = stack.currentItem
            if (item && item.viewTitle && item.viewTitle.length)
                root.currentSection = item.viewTitle
        }
    }

    // Toast overlay — always above the StackView, listens to App.notification.
    Toast {
        id: toastLayer
    }

    EditorWindow { id: editor }
    WindowEdges { host: root }
}

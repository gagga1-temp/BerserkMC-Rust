// SPDX-License-Identifier: Apache-2.0
// Assistant de création et d’importation d’instances.

import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15

import BerserkMC.Ui 1.0
import "../components"

Rectangle {
    id: page
    color: Theme.bgBase

    readonly property string viewTitle: "NOUVELLE INSTANCE"
    signal back()
    signal created(string instanceName, string version, string loader)

    property int tabIndex: 0  // 0=Vanilla, 1=Modrinth, 2=CurseForge, 3=Import
    property string selectedLoader: "Aucun"
    property string selectedVersion: ""
    property string instanceName: ""
    // The name field is pre-filled from the current selection, but stays fully
    // editable: as soon as the user types (or clears) it we stop overwriting it.
    property bool nameEdited: false
    // Loader compatibility filter, recomputed whenever the loader pill changes.
    // Mirrors QmlBridge::loaderVersionFilter():
    //   ok       - the loader index could be loaded
    //   all      - the loader runs on every Minecraft version (Fabric/Quilt)
    //   versions - the Minecraft versions the loader targets when all is false
    property var loaderFilter: ({ ok: true, all: true, versions: [] })

    // The Create button is only valid once a name and a version are known —
    // this blocks the old "fires with the default version before load" path.
    readonly property bool canCreate: tabIndex === 0
        && instanceName.trim().length > 0
        && selectedVersion.length > 0
        && !loadingVersions

    ListModel {
        id: tabs
        ListElement { label: "Vanilla";      icon: "qrc:/icons/berserkmc/256x256/minecraft.png";   available: true }
        ListElement { label: "Modrinth";     icon: "qrc:/icons/modrinth.png";   available: true }
        ListElement { label: "CurseForge";   icon: "qrc:/icons/curseforge.png";   available: true }
        ListElement { label: "Importer";     icon: "upload"; available: true }
    }

    // Version list comes from the cpp meta index (App.minecraftVersions()) —
    // the same source instance creation resolves against, so any version shown
    // here is guaranteed to resolve at creation. It also uses the local meta
    // cache, so it works without hitting Mojang directly.
    property string latestRelease: ""
    property string latestSnapshot: ""
    property string filter: "release"          // release | snapshot | old | all
    property bool loadingVersions: true
    property string loadError: ""

    ListModel { id: allVersions }
    ListModel { id: versions }     // filtered view bound to the list UI

    // ---- Loader compatibility filtering -----------------------------------
    // Selecting a mod loader narrows the Minecraft version list to the versions
    // that loader actually targets (Forge/NeoForge pin exact versions;
    // Fabric/Quilt match every version). The index may need a one-shot download,
    // so this mirrors the previous blocking load but runs only when the pill
    // changes instead of on every list row.
    function refreshLoaderFilter() {
        if (typeof App === "undefined") {
            page.loaderFilter = ({ ok: true, all: true, versions: [] })
            return
        }
        page.loaderFilter = App.loaderVersionFilter(page.selectedLoader)
    }

    function loaderMatches(id) {
        if (page.selectedLoader.length === 0 || page.selectedLoader === "Aucun")
            return true
        var f = page.loaderFilter
        if (!f || !f.ok || f.all) return true
        return f.versions.indexOf(id) >= 0
    }

    function versionInList(id) {
        for (var i = 0; i < versions.count; ++i) {
            if (versions.get(i).id_ === id) return true
        }
        return false
    }

    function rebuildVersions() {
        versions.clear()
        var seen = 0
        for (var i = 0; i < allVersions.count; ++i) {
            var v = allVersions.get(i)
            if (!loaderMatches(v.id_)) continue
            var keep = false
            if (page.filter === "all") keep = true
            else if (page.filter === "release") keep = (v.type === "release")
            else if (page.filter === "snapshot") keep = (v.type === "snapshot")
            else if (page.filter === "old") keep = (v.type === "old_beta" || v.type === "old_alpha")
            if (!keep) continue
            versions.append({
                id_: v.id_,
                badge: v.id_ === page.latestRelease ? "LATEST"
                     : v.id_ === page.latestSnapshot ? "SNAPSHOT"
                     : v.type.replace("_", " ").toUpperCase(),
                type: v.type
            })
            seen++
            if (seen >= 400) break    // cap render cost; old Minecraft has 1000+ snaps
        }
        // Keep the selection valid for the active loader + filter: if the
        // current pick is no longer offered, fall back to the newest match.
        if (!versionInList(page.selectedVersion))
            page.selectedVersion = versions.count > 0 ? versions.get(0).id_ : ""
        page.applyAutoName()
    }
    onFilterChanged: rebuildVersions()
    onSelectedLoaderChanged: {
        refreshLoaderFilter()
        rebuildVersions()
    }

    // Suggested name derived from the current selection (version + loader).
    function defaultInstanceName() {
        if (page.selectedVersion.length === 0) return ""
        if (page.selectedLoader.length > 0 && page.selectedLoader !== "Aucun")
            return page.selectedVersion + " " + page.selectedLoader
        return page.selectedVersion
    }

    // Fill the name field with the suggestion, but never overwrite what the
    // user typed: after the first manual edit/erase, the field is theirs.
    function applyAutoName() {
        if (page.nameEdited) return
        var n = defaultInstanceName()
        page.instanceName = n
        if (nameInput) nameInput.text = n
    }

    function refreshVersions() {
        if (typeof App === "undefined") return
        page.loadingVersions = App.minecraftVersionsLoading()
        var data = App.minecraftVersions()
        page.latestRelease = ""
        page.latestSnapshot = ""
        var relT = -1, snapT = -1
        allVersions.clear()
        for (var i = 0; i < data.length; ++i) {
            var v = data[i]
            var t = Number(v.time)
            if (v.type === "release" && t > relT)  { relT = t;  page.latestRelease = v.id }
            if (v.type === "snapshot" && t > snapT) { snapT = t; page.latestSnapshot = v.id }
            allVersions.append({
                id_: v.id,
                type: v.type,                 // release | snapshot | old_beta | old_alpha
                releaseTime: t
            })
        }
        page.loadingVersions = App.minecraftVersionsLoading()
        page.loadError = (!page.loadingVersions && allVersions.count === 0)
            ? qsTr("Aucune version disponible (métadonnées Minecraft non chargées).")
            : ""
        refreshLoaderFilter()
        rebuildVersions()
    }

    Connections {
        target: (typeof App !== "undefined") ? App : null
        function onVersionListChanged() { page.refreshVersions() }
        function onProjectInstalled(instanceId, pack) {
            if (pack && page.visible && !App.installingProject && (page.tabIndex === 1 || page.tabIndex === 2)) page.back()
        }
    }

    Component.onCompleted: refreshVersions()

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        PageHeader {
            Layout.fillWidth: true
            iconName: "plus"
            title: qsTr("Nouvelle instance")
            subtitle: page.tabIndex === 1 || page.tabIndex === 2 ? qsTr("Parcourir les modpacks et les mods") : page.loadingVersions
                ? qsTr("Chargement du manifest…")
                : (page.selectedLoader.length > 0 && page.selectedLoader !== "Aucun"
                    ? qsTr("%1 versions compatibles avec %2").arg(versions.count).arg(page.selectedLoader)
                    : qsTr("%1 versions disponibles").arg(versions.count))
            onBack: page.back()
        }

        // ===== Body =====
        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            // Left tab strip
            Rectangle {
                Layout.preferredWidth: 220
                Layout.fillHeight: true
                color: Theme.bgSurface

                Rectangle {
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    width: 1
                    color: Theme.borderSubtle
                }

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 12
                    spacing: 4

                    Repeater {
                        model: tabs
                        delegate: Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: 44
                            radius: Theme.radiusMd
                            opacity: model.available ? 1 : 0.4
                            color: index === page.tabIndex
                                ? Theme.accentSoft
                                : (tabHover.containsMouse && model.available ? Theme.bgElevated : "transparent")
                            border.color: index === page.tabIndex ? Theme.accentRing : "transparent"
                            border.width: 1
                            Behavior on color { ColorAnimation { duration: Theme.durFast } }

                            // Accent stripe on the left edge when active.
                            Rectangle {
                                anchors.left: parent.left
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.leftMargin: 4
                                width: 3
                                height: parent.height - 16
                                radius: 1.5
                                color: Theme.accentStrong
                                visible: index === page.tabIndex
                            }

                            Row {
                                anchors.left: parent.left
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.leftMargin: 14
                                spacing: 12

                                Icon {
                                    anchors.verticalCenter: parent.verticalCenter
                                    name: model.icon
                                    scale: fullColor ? 1.25 : 1
                                    smooth: true
                                    color: index === page.tabIndex ? Theme.accentStrong : Theme.textMuted
                                    size: 16
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: qsTr(model.label)
                                    color: index === page.tabIndex ? Theme.accentStrong : Theme.textPrimary
                                    font.family: Theme.fontBody
                                    font.pointSize: 11
                                    font.weight: Font.DemiBold
                                }
                            }

                            MouseArea {
                                id: tabHover
                                anchors.fill: parent
                                hoverEnabled: true
                                enabled: model.available
                                cursorShape: model.available ? Qt.PointingHandCursor : Qt.ForbiddenCursor
                                onClicked: page.tabIndex = index
                                ToolTip.visible: tabHover.containsMouse && !model.available
                                ToolTip.text: qsTr("Bientôt disponible dans BerserkMC")
                                ToolTip.delay: 250
                            }
                        }
                    }
                    Item { Layout.fillHeight: true }
                }
            }

            ProjectBrowser {
                sourceName: page.tabIndex === 1 || page.tabIndex === 2 ? tabs.get(page.tabIndex).label : ""
                visible: !!sourceName
                Layout.fillWidth: true
                Layout.fillHeight: true
            }
            ScrollView {
                visible: page.tabIndex === 0 || page.tabIndex === 3
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true

                ColumnLayout {
                    width: parent.parent.availableWidth
                    spacing: 22

                    // Heading
                    Column {
                        Layout.topMargin: 28
                        Layout.leftMargin: 36
                        Layout.rightMargin: 36
                        spacing: 4

                        Text {
                            text: qsTr(tabs.get(page.tabIndex).label)
                            color: Theme.textPrimary
                            font.family: Theme.fontBody
                            font.pointSize: 18
                            font.weight: Font.Bold
                        }
                        Text {
                            text: page.tabIndex === 0
                                ? qsTr("Crée une instance vanilla ou avec un mod loader (Fabric / Forge / Quilt / NeoForge).")
                                : qsTr("Cette source n'est pas encore disponible dans BerserkMC.")
                            color: Theme.textDim
                            font.family: Theme.fontBody
                            font.pointSize: 10
                        }
                    }

                    // Form (Vanilla only for now)
                    ColumnLayout {
                        visible: page.tabIndex === 0
                        Layout.leftMargin: 36
                        Layout.rightMargin: 36
                        Layout.fillWidth: true
                        spacing: 22

                        // Name
                        Column {
                            Layout.fillWidth: true
                            spacing: 6
                            Text {
                                text: qsTr("NOM DE L'INSTANCE")
                                color: Theme.textDim
                                font.family: Theme.fontBody
                                font.pointSize: 9
                                font.letterSpacing: 1
                                font.weight: Font.DemiBold
                            }
                            Rectangle {
                                width: parent.width
                                implicitHeight: 42
                                radius: Theme.radiusMd
                                color: Theme.bgInput
                                border.color: nameInput.activeFocus ? Theme.accentRing : Theme.borderSubtle
                                border.width: 1
                                Behavior on border.color { ColorAnimation { duration: Theme.durFast } }
                                TextField {
                                    id: nameInput
                                    anchors.fill: parent
                                    anchors.leftMargin: 14
                                    anchors.rightMargin: 14
                                    placeholderText: qsTr("Ex. Ma survie")
                                    color: Theme.textPrimary
                                    font.family: Theme.fontBody
                                    font.pointSize: 11
                                    background: null
                                    verticalAlignment: TextInput.AlignVCenter
                                    // onTextEdited fires only for user input, so a
                                    // programmatic auto-name never marks the field dirty.
                                    onTextEdited: {
                                        page.instanceName = text
                                        page.nameEdited = true
                                    }
                                }
                            }
                        }

                        // Loader pills
                        Column {
                            Layout.fillWidth: true
                            spacing: 6
                            Text {
                                text: qsTr("MOD LOADER")
                                color: Theme.textDim
                                font.family: Theme.fontBody
                                font.pointSize: 9
                                font.letterSpacing: 1
                                font.weight: Font.DemiBold
                            }
                            Flow {
                                width: parent.width
                                spacing: 6
                                Repeater {
                                    model: [ "Aucun", "Fabric", "Forge", "Quilt", "NeoForge" ]
                                    delegate: Rectangle {
                                        implicitHeight: 32
                                        implicitWidth: pillText.implicitWidth + 24
                                        radius: 999
                                        color: page.selectedLoader === modelData
                                            ? Theme.accentSoft
                                            : (pillHover.containsMouse ? Theme.bgElevated : Theme.bgSurface)
                                        border.color: page.selectedLoader === modelData ? Theme.accentRing : Theme.borderSubtle
                                        border.width: 1
                                        Behavior on color { ColorAnimation { duration: Theme.durFast } }
                                        Text {
                                            id: pillText
                                            anchors.centerIn: parent
                                            text: modelData
                                            color: page.selectedLoader === modelData ? Theme.accentStrong : Theme.textMuted
                                            font.family: Theme.fontBody
                                            font.pointSize: 11
                                        }
                                        MouseArea {
                                            id: pillHover
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            // Selecting a loader re-filters the Minecraft
                                            // list below (onSelectedLoaderChanged).
                                            onClicked: page.selectedLoader = modelData
                                        }
                                    }
                                }
                            }
                        }

                        // Versions
                        Column {
                            Layout.fillWidth: true
                            spacing: 8

                            // Header: label + status + filter chips
                            RowLayout {
                                width: parent.width
                                spacing: 8

                                Text {
                                    text: qsTr("VERSION MINECRAFT")
                                    color: Theme.textDim
                                    font.family: Theme.fontBody
                                    font.pointSize: 9
                                    font.letterSpacing: 1
                                    font.weight: Font.DemiBold
                                }
                                Text {
                                    visible: page.loadingVersions
                                    text: qsTr("· chargement…")
                                    color: Theme.textDim
                                    font.family: Theme.fontBody
                                    font.pointSize: 9
                                }
                                Text {
                                    visible: !page.loadingVersions && !page.loadError
                                    text: qsTr("· %1 résultats").arg(versions.count)
                                    color: Theme.textDim
                                    font.family: Theme.fontBody
                                    font.pointSize: 9
                                }

                                Item { Layout.fillWidth: true }

                                Repeater {
                                    model: [
                                        { key: "release",  label: qsTr("Releases") },
                                        { key: "snapshot", label: qsTr("Snapshots") },
                                        { key: "old",      label: qsTr("Old") },
                                        { key: "all",      label: qsTr("Tout") }
                                    ]
                                    delegate: Rectangle {
                                        implicitHeight: 24
                                        implicitWidth: chipText.implicitWidth + 18
                                        radius: 999
                                        color: page.filter === modelData.key
                                            ? Theme.accentSoft
                                            : (chipHover.containsMouse ? Theme.bgElevated : "transparent")
                                        border.color: page.filter === modelData.key
                                            ? Theme.accentRing
                                            : Theme.borderSubtle
                                        border.width: 1
                                        Behavior on color { ColorAnimation { duration: Theme.durFast } }
                                        Text {
                                            id: chipText
                                            anchors.centerIn: parent
                                            text: modelData.label
                                            color: page.filter === modelData.key
                                                ? Theme.accentStrong
                                                : Theme.textMuted
                                            font.family: Theme.fontBody
                                            font.pointSize: 9
                                            font.weight: Font.DemiBold
                                        }
                                        MouseArea {
                                            id: chipHover
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: page.filter = modelData.key
                                        }
                                    }
                                }
                            }

                            // Error banner
                            Rectangle {
                                visible: page.loadError.length > 0
                                width: parent.width
                                implicitHeight: errText.implicitHeight + 20
                                radius: Theme.radiusMd
                                color: Qt.rgba(1, 0.36, 0.36, 0.08)
                                border.color: Qt.rgba(1, 0.36, 0.36, 0.3)
                                border.width: 1
                                Row {
                                    anchors.fill: parent
                                    anchors.margins: 10
                                    spacing: 10
                                    Text {
                                        id: errText
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: page.loadError
                                        color: "#ffa9a9"
                                        font.family: Theme.fontBody
                                        font.pointSize: 10
                                    }
                                    IconButton {
                                        anchors.verticalCenter: parent.verticalCenter
                                        variant: "filled"
                                        dense: true
                                        text: qsTr("Réessayer")
                                        onClicked: {
                                            if (typeof App !== "undefined")
                                                App.retryMinecraftVersions()
                                            page.refreshVersions()
                                        }
                                    }
                                }
                            }

                            // List
                            Rectangle {
                                width: parent.width
                                implicitHeight: 280
                                radius: Theme.radiusMd
                                color: Theme.bgSurface
                                border.color: Theme.borderSubtle
                                border.width: 1
                                clip: true

                                Column {
                                    anchors.centerIn: parent
                                    visible: page.loadingVersions
                                    spacing: 8
                                    Text {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        text: qsTr("Récupération de toutes les versions Minecraft…")
                                        color: Theme.textMuted
                                        font.family: Theme.fontBody
                                        font.pointSize: 11
                                    }
                                    Text {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        text: qsTr("(manifest officiel Mojang)")
                                        color: Theme.textDim
                                        font.family: Theme.fontBody
                                        font.pointSize: 9
                                    }
                                }

                                ListView {
                                    id: versionListView
                                    anchors.fill: parent
                                    visible: !page.loadingVersions && versions.count > 0
                                    model: versions
                                    spacing: 0
                                    clip: true
                                    boundsBehavior: Flickable.StopAtBounds
                                    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                                    delegate: Rectangle {
                                        width: ListView.view.width
                                        implicitHeight: 38
                                        color: page.selectedVersion === model.id_
                                            ? Theme.accentSoft
                                            : (vHover.containsMouse ? Theme.bgElevated : "transparent")
                                        Behavior on color { ColorAnimation { duration: Theme.durFast } }

                                        RowLayout {
                                            anchors.fill: parent
                                            anchors.leftMargin: 14
                                            anchors.rightMargin: 14
                                            spacing: 14

                                            Text {
                                                text: model.id_
                                                color: page.selectedVersion === model.id_ ? Theme.accentStrong : Theme.textPrimary
                                                font.family: Theme.fontBody
                                                font.pointSize: 11
                                                font.weight: Font.DemiBold
                                            }
                                            Item { Layout.fillWidth: true }
                                            Rectangle {
                                                radius: 4
                                                implicitHeight: 16
                                                implicitWidth: badge.implicitWidth + 10
                                                color: page.selectedVersion === model.id_ ? Theme.accent : Theme.bgInput
                                                Text {
                                                    id: badge
                                                    anchors.centerIn: parent
                                                    text: model.badge
                                                    color: page.selectedVersion === model.id_ ? "white" : Theme.textMuted
                                                    font.family: Theme.fontBody
                                                    font.pointSize: 8
                                                    font.weight: Font.Bold
                                                    font.letterSpacing: 0.5
                                                }
                                            }
                                        }
                                        MouseArea {
                                            id: vHover
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: {
                                                page.selectedVersion = model.id_
                                                page.applyAutoName()
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        Item { implicitHeight: 12 }

                        // Footer actions
                        Row {
                            Layout.alignment: Qt.AlignRight
                            spacing: 8
                            IconButton {
                                variant: "ghost"
                                text: qsTr("Annuler")
                                onClicked: page.back()
                            }
                            IconButton {
                                variant: "primary"
                                iconName: "play"
                                text: qsTr("Créer l'instance")
                                enabled: page.canCreate
                                onClicked: page.created(page.instanceName, page.selectedVersion, page.selectedLoader)
                            }
                        }
                    }

                    // Import local.
                    Column {
                        visible: page.tabIndex === 3
                        Layout.leftMargin: 36
                        Layout.rightMargin: 36
                        Layout.fillWidth: true
                        spacing: 12
                        Text {
                            text: qsTr("Importer un modpack (URL ou fichier .zip/.mrpack)")
                            color: Theme.textPrimary
                            font.family: Theme.fontBody
                            font.pointSize: 12
                            font.weight: Font.DemiBold
                            wrapMode: Text.WordWrap
                            width: parent.width
                        }
                        Text {
                            text: qsTr("Colle un lien Modrinth/CurseForge ou choisis un fichier local.")
                            color: Theme.textMuted
                            font.family: Theme.fontBody
                            font.pointSize: 10
                            wrapMode: Text.WordWrap
                            width: parent.width
                        }
                        Row {
                            width: parent.width
                            spacing: 8
                            Rectangle {
                                width: parent.width - 100
                                height: 40
                                radius: Theme.radiusMd
                                color: Theme.bgInput
                                border.color: importSource.activeFocus ? Theme.accentRing : Theme.borderSubtle
                                border.width: 1
                                TextField {
                                    id: importSource
                                    anchors.fill: parent
                                    anchors.leftMargin: 14
                                    anchors.rightMargin: 14
                                    placeholderText: qsTr("https://modrinth.com/modpack/... ou chemin local")
                                    color: Theme.textPrimary
                                    font.family: Theme.fontBody
                                    font.pointSize: 11
                                    background: null
                                    verticalAlignment: TextInput.AlignVCenter
                                }
                            }
                            IconButton {
                                text: qsTr("Parcourir")
                                variant: "filled"
                                onClicked: {
                                    var p = App.pickImportFile()
                                    if (p && p.length > 0) importSource.text = p
                                }
                            }
                        }
                        Row {
                            Layout.alignment: Qt.AlignRight
                            spacing: 8
                            IconButton {
                                variant: "ghost"
                                text: qsTr("Annuler")
                                onClicked: page.back()
                            }
                            IconButton {
                                variant: "primary"
                                iconName: "upload"
                                text: qsTr("Importer")
                                enabled: importSource.text.trim().length > 0
                                onClicked: {
                                    if (typeof App !== "undefined")
                                        App.importInstance(importSource.text.trim())
                                    page.back()
                                }
                            }
                        }
                    }

                    Item { Layout.fillHeight: true }
                }
            }
        }
    }
}

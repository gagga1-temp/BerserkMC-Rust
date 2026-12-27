// SPDX-License-Identifier: Apache-2.0
import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15
import BerserkMC.Ui 1.0
import "../components"

Item {
    id: view
    property string sourceName
    readonly property bool curse: sourceName === "CurseForge"
    property bool packs: true
    property int pageNumber: 0
    property string pending: ""
    property string errorText: ""
    property bool hasNext: false
    property var selected: ({})
    readonly property var categories: {
        var list = [[qsTr("Toutes catégories"),""]]
        if (curse && packs) return list.concat([[qsTr("Aventure et RPG"),"47"],[qsTr("Combat"),"41"],[qsTr("Exploration"),"45"],
            [qsTr("Expert"),"93"],[qsTr("Hardcore"),"50"],[qsTr("Léger"),"40"],[qsTr("Magie"),"53"],[qsTr("Multijoueur"),"44"],
            [qsTr("Quêtes"),"43"],[qsTr("Skyblock"),"46"],[qsTr("Technologie"),"51"]])
        if (curse) return list.concat([[qsTr("Aventure et RPG"),"20"],[qsTr("Bibliothèques"),"28"],[qsTr("Carte et infos"),"1"],
            [qsTr("Créatures"),"32"],[qsTr("Décoration"),"29"],[qsTr("Génération"),"31"],[qsTr("Magie"),"8"],[qsTr("Nourriture"),"37"],
            [qsTr("Optimisation"),"83"],[qsTr("Stockage"),"6"],[qsTr("Technologie"),"9"],[qsTr("Utilitaires"),"72"]])
        if (packs) return list.concat([[qsTr("Aventure"),"adventure"],[qsTr("Combat"),"combat"],[qsTr("Défi"),"challenging"],
            ["Généraliste","kitchen-sink"],[qsTr("Léger"),"lightweight"],[qsTr("Magie"),"magic"],[qsTr("Multijoueur"),"multiplayer"],
            [qsTr("Optimisation"),"optimization"],[qsTr("Quêtes"),"quests"],[qsTr("Technologie"),"technology"]])
        return list.concat([[qsTr("Aventure"),"adventure"],[qsTr("Bibliothèques"),"library"],[qsTr("Créatures"),"mobs"],
            [qsTr("Décoration"),"decoration"],[qsTr("Équipement"),"equipment"],[qsTr("Génération"),"worldgen"],[qsTr("Magie"),"magic"],
            [qsTr("Nourriture"),"food"],[qsTr("Optimisation"),"optimization"],[qsTr("Stockage"),"storage"],[qsTr("Technologie"),"technology"],[qsTr("Utilitaires"),"utility"]])
    }
    function resetFilters() {
        category.currentIndex = 0
        search.clear()
        request(0)
    }
    function request(n) {
        delay.stop()
        pending = ""
        results.model = []
        hasNext = false
        errorText = ""
        pageNumber = n
        if (!sourceName) return
        var item = categories[category.currentIndex] || categories[0]
        pending = App.searchProjects({source: sourceName, pack: packs, page: n, sort: order.currentIndex,
                                      category: item[1], term: search.text.trim()})
        if (!pending) errorText = qsTr("Impossible de démarrer la recherche.")
    }
    function dateLabel(raw) {
        var a = (raw || "").slice(0,10).split("-")
        return a.length === 3 ? a.reverse().join("/") : "—"
    }
    property bool ready: false
    Component.onCompleted: { ready = true; if (sourceName) request(0) }
    onSourceNameChanged: if (ready) resetFilters()
    onPacksChanged: if (ready) resetFilters()
    Timer { id: delay; interval: 450; onTriggered: view.request(0) }
    Connections {
        target: App
        function onProjectsReady(tag, result, error) {
            if (tag !== view.pending) return
            view.pending = ""
            view.errorText = error
            results.model = result.rows || []
            results.positionViewAtBeginning()
            view.hasNext = !!result.next
        }
    }

    component Selector: ComboBox {
        id: choice
        implicitHeight: 36
        font.family: Theme.fontBody
        font.pointSize: 10
        palette.button: Theme.bgElevated
        palette.window: Theme.bgElevated
        palette.base: Theme.bgElevated
        palette.text: Theme.textPrimary
        palette.buttonText: Theme.textPrimary
        palette.windowText: Theme.textPrimary
        palette.highlight: Theme.accentSoft
        palette.highlightedText: Theme.accentStrong
        background: Rectangle {
            radius: Theme.radiusMd
            color: Theme.bgElevated
            border.color: choice.activeFocus ? Theme.accentRing : Theme.borderSubtle
        }
        contentItem: Text {
            text: choice.displayText
            textFormat: Text.PlainText
            color: Theme.textPrimary
            font: choice.font
            verticalAlignment: Text.AlignVCenter
            leftPadding: 10
            rightPadding: 3
            elide: Text.ElideRight
        }
    }
    ColumnLayout {
        anchors.fill: parent
        anchors.margins: view.width < 600 ? 12 : 20
        spacing: 10
        RowLayout {
            spacing: 8
            Text {
                Layout.fillWidth: true
                text: view.sourceName
                color: Theme.textPrimary
                font.family: Theme.fontBody
                font.pointSize: 16
                font.bold: true
            }
            IconButton { text: qsTr("Modpacks"); variant: view.packs ? "primary" : "ghost"; onClicked: view.packs = true }
            IconButton { text: qsTr("Mods"); variant: !view.packs ? "primary" : "ghost"; onClicked: view.packs = false }
        }
        RowLayout {
            spacing: 8
            TextField {
                id: search
                Layout.fillWidth: true
                Layout.minimumWidth: 105
                Layout.preferredHeight: 36
                maximumLength: 100
                placeholderText: qsTr("Rechercher…")
                placeholderTextColor: Theme.textDim
                color: Theme.textPrimary
                font.family: Theme.fontBody
                leftPadding: 12
                background: Rectangle { radius: Theme.radiusMd; color: Theme.bgSurface; border.color: search.activeFocus ? Theme.accentRing : Theme.borderSubtle }
                onTextEdited: { view.pending = ""; view.hasNext = false; results.model = []; delay.restart() }
                onAccepted: view.request(0)
            }
            Selector {
                id: order
                Layout.preferredWidth: 174
                model: [qsTr("Téléchargements"), qsTr("Mis à jour"), view.curse ? qsTr("Nom (A–Z)") : qsTr("Pertinence")]
                onActivated: view.request(0)
            }
            Selector {
                id: category
                Layout.preferredWidth: 177
                model: view.categories.map(function(c) { return c[0] })
                onActivated: view.request(0)
            }
        }
        Item {
            Layout.fillHeight: true
            Layout.fillWidth: true
            ListView {
                id: results
                anchors.fill: parent
                clip: true
                spacing: 8
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}
                delegate: Rectangle {
                    width: results.width - 10
                    height: width < 550 ? 154 : 140
                    radius: Theme.radiusMd
                    color: Theme.bgSurface
                    border.color: Theme.borderSubtle
                    RowLayout {
                        anchors.fill: parent
                        anchors.margins: 12
                        spacing: 12
                        ColumnLayout {
                            Layout.preferredWidth: 94
                            Layout.maximumWidth: 94
                            spacing: 9
                            Image {
                                Layout.alignment: Qt.AlignHCenter
                                Layout.preferredWidth: 66
                                Layout.preferredHeight: 66
                                source: modelData.image || (view.curse ? "qrc:/icons/curseforge.png" : "qrc:/icons/modrinth.png")
                                fillMode: Image.PreserveAspectFit
                                mipmap: true
                            }
                            IconButton {
                                Layout.fillWidth: true
                                variant: "primary"
                                dense: true
                                text: qsTr("Installer")
                                onClicked: { view.selected = modelData; destination.currentIndex = 0; confirm.open() }
                            }
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 3
                            Text {
                                Layout.fillWidth: true
                                text: modelData.title || ""
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                font.family: Theme.fontBody
                                font.bold: true
                                font.pointSize: 12
                                color: Theme.textPrimary
                            }
                            Text {
                                Layout.fillWidth: true
                                text: qsTr("Par %1").arg(modelData.author || "—")
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: Theme.accentStrong
                                font.family: Theme.fontBody
                                font.pointSize: 9
                            }
                            Text {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                text: modelData.description || ""
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                maximumLineCount: 2
                                elide: Text.ElideRight
                                font.family: Theme.fontBody
                                font.pointSize: 10
                                color: Theme.textMuted
                                verticalAlignment: Text.AlignVCenter
                            }
                            Text {
                                Layout.fillWidth: true
                                text: qsTr("%1 téléchargements   ·   Mis à jour le %2   ·   Minecraft %3")
                                    .arg(Number(modelData.downloads || 0).toLocaleString(Qt.locale(App.language), "f", 0))
                                    .arg(view.dateLabel(modelData.updated)).arg(modelData.mc)
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                font.family: Theme.fontBody
                                font.pointSize: 9
                                color: Theme.textDim
                            }
                        }
                    }
                }
            }
            Column {
                anchors.centerIn: parent
                width: parent.width - 30
                spacing: 12
                visible: !results.count
                BusyIndicator { anchors.horizontalCenter: parent.horizontalCenter; running: !!view.pending || delay.running; visible: running }
                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    color: Theme.textMuted
                    text: view.pending || delay.running ? qsTr("Recherche en cours…") : view.errorText || qsTr("Aucun projet trouvé.")
                }
                IconButton {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: qsTr("Réessayer")
                    visible: !!view.errorText
                    onClicked: view.request(view.pageNumber)
                }
            }
        }
        RowLayout {
            Text {
                Layout.fillWidth: true
                elide: Text.ElideRight
                text: view.curse ? qsTr("Données de Modpack Index") : "Modrinth"
                font.family: Theme.fontBody
                font.pointSize: 9
                color: Theme.textDim
            }
            IconButton { text: qsTr("Précédent"); dense: true; enabled: !view.pending && view.pageNumber > 0; onClicked: view.request(view.pageNumber - 1) }
            Text { text: (view.pageNumber + 1).toString(); color: Theme.textPrimary }
            IconButton { text: qsTr("Suivant"); dense: true; enabled: view.hasNext; onClicked: view.request(view.pageNumber + 1) }
        }
    }

    Popup {
        id: confirm
        parent: Overlay.overlay
        anchors.centerIn: parent
        width: Math.min(440, parent.width - 32)
        modal: true
        focus: true
        padding: 20
        readonly property var targets: App.instances.filter(function(i) { return i.loader !== "Vanilla" })
        background: Rectangle { color: Theme.bgElevated; radius: Theme.radiusLg; border.color: Theme.border }
        contentItem: ColumnLayout {
            spacing: 14
            Text {
                Layout.fillWidth: true
                text: view.selected.title || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: Theme.textPrimary
                font.family: Theme.fontBody
                font.pointSize: 14
                font.bold: true
            }
            Text {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: Theme.textMuted
                font.family: Theme.fontBody
                text: view.packs ? qsTr("Créer une nouvelle instance avec ce modpack et ses fichiers requis ?")
                    : confirm.targets.length ? qsTr("Choisis l’instance qui recevra le mod et ses dépendances requises.")
                    : qsTr("Crée d’abord une instance Fabric, Forge, NeoForge ou Quilt dans Vanilla.")
            }
            Selector {
                id: destination
                visible: !view.packs && confirm.targets.length > 0
                Layout.fillWidth: true
                model: confirm.targets.map(function(i) { return i.name + " · " + i.loader + " " + i.version })
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                IconButton { text: qsTr("Annuler"); onClicked: confirm.close() }
                IconButton {
                    text: qsTr("Installer")
                    variant: "primary"
                    enabled: view.packs || !!confirm.targets[destination.currentIndex]
                    onClicked: {
                        App.installProject({cover: view.packs ? (view.selected.image || "") : "", title: view.selected.title, source: view.sourceName, pack: view.packs, project: view.selected.project,
                                                 release: view.selected.release || ""}, view.packs ? "" : confirm.targets[destination.currentIndex].id)
                        confirm.close()
                    }
                }
            }
        }
    }
}

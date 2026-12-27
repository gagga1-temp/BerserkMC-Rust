// SPDX-License-Identifier: Apache-2.0
import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15
import QtQuick.Window 2.15
import BerserkMC.Ui 1.0
import "../components" as C

ApplicationWindow {
    id: win
    LayoutMirroring.enabled: App.language === "ar"
    LayoutMirroring.childrenInherit: true
    objectName: "instanceEditor"
    width: 1020; height: 674
    minimumWidth: 860; minimumHeight: 610
    title: qsTr("Éditer · ") + (info.name || "BerserkMC")
    color: Theme.bgBase
    flags: Qt.Window | Qt.FramelessWindowHint | Qt.WindowSystemMenuHint | Qt.WindowMinMaxButtonsHint | Qt.WindowCloseButtonHint
    modality: Qt.WindowModal
    property var info: ({})
    property string page: "version"
    property var rows: []
    property int selected: -1
    property string pickUid: ""
    property var choices: []
    property string pickStatus: ""
    readonly property string instanceId: info.id || ""
    readonly property bool busy: instanceId.length > 0 && App.runningInstances.indexOf(instanceId) >= 0
    readonly property bool mods: page === "mods" || page === "coremods"
    readonly property string previewIcon: ({
        mods:"cube", coremods:"cube", texturepacks:"pack", resourcepacks:"pack", saves:"worlds", servers:"link", screenshots:"camera"
    })[page] || ""
    readonly property bool versionPage: page === "version"
    readonly property bool listPage: ["notes","settings","console"].indexOf(page) < 0
    readonly property var current: rows[selected] || ({})
    readonly property int minor: (info.version || "").indexOf("1.") === 0 ? Number(info.version.split(".")[1]) : 99
    readonly property var pages: [
        ["version","cube",qsTr("Version")], ["mods","mods",qsTr("Mods")], ["coremods","gear",qsTr("Mods principaux")],
        [minor<6?"texturepacks":"resourcepacks","pack",minor<6?qsTr("Textures"):qsTr("Ressources")],
        ["shaderpacks","star",qsTr("Shaders")], ["saves","worlds",qsTr("Mondes")], ["servers","link",qsTr("Serveurs")],
        ["screenshots","camera",qsTr("Captures")], ["notes","note",qsTr("Notes")], ["settings","gear",qsTr("Réglages")],
        ["console","dots-h",qsTr("Journal du jeu")], ["logs","folder",qsTr("Autres journaux")]
    ]
    readonly property var loaders: [["Forge","net.minecraftforge",true],["NeoForge","net.neoforged",minor>=20],
                                    ["Fabric","net.fabricmc.fabric-loader",minor>=14],["Quilt","org.quiltmc.quilt-loader",minor>=14]]
    function refresh() {
        var key = current.uid || ""
        for(var i=0;i<App.instances.length;i++)
            if(App.instances[i].id===instanceId) info=App.instances[i]
        rows = listPage ? App.editorRows(instanceId,page) : []
        selected = rows.length ? 0 : -1
        for(i=0;i<rows.length;i++) if(rows[i].uid===key) selected=i
        if(page==="console") journal.text=App.editorText(instanceId,false)
    }
    Popup {
        id: screenshotPreview
        parent: Overlay.overlay
        width: parent.width
        height: parent.height
        padding: 0
        modal: true
        focus: true
        closePolicy: Popup.NoAutoClose
        background: Rectangle { color: Theme.bgBase }
        onClosed: fullImage.source = ""
        contentItem: Item {
            Image {
                id: fullImage
                anchors.fill: parent
                anchors.margins: 48
                asynchronous: true
                cache: false
                fillMode: Image.PreserveAspectFit
                sourceSize: Qt.size(win.width * Screen.devicePixelRatio, win.height * Screen.devicePixelRatio)
            }
            ToolButton {
                x: 8
                y: 8
                width: 36
                height: 36
                Accessible.name: qsTr("Fermer l’aperçu")
                background: Rectangle { radius: Theme.radiusMd; color: parent.hovered ? Theme.bgElevated : Theme.bgSurface }
                contentItem: Text {
                    text: "×"
                    color: Theme.textPrimary
                    font.pixelSize: 24
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
                onClicked: screenshotPreview.close()
            }
        }
    }

    onVisibleChanged: if (!visible) screenshotPreview.close()
    function navigate(key) {
        screenshotPreview.close()
        page = key==="worlds" ? "saves" : (key || "version")
        filter.text=""
        refresh()
    }
    function action(op,key,value) {
        var ok=App.editorAction(instanceId,op,key||"",value||"")
        if(ok && op!=="choices") refresh()
        return ok
    }
    function files(op,name) {
        App.editorFiles(instanceId,page,op,name||"")
        refresh()
    }
    function choose(uid) {
        if(uid==="net.minecraft" && info.loader!=="Vanilla"){ App.notification("info",qsTr("Retire d’abord le chargeur pour changer de version Minecraft.")); return }
        pickUid=uid
        choices=[]
        findVersion.text=""
        pickStatus=qsTr("Chargement…")
        if(action("choices",uid)) picker.open()
    }
    function label(uid) {
        for(var i=0;i<loaders.length;i++) if(loaders[i][1]===uid) return loaders[i][0]
        return "Minecraft"
    }
    Connections {
        target: App
        function onEditorRequested(item,section) {
            win.info=item
            notes.text=App.editorText(item.id,true)
            instanceName.text=item.name
            javaPath.text=item.javaPath||""
            ram.text=item.ram?String(item.ram):""
            win.navigate(section)
            win.show()
            win.raise()
            win.requestActivate()
        }
        function onChoicesReady(tag,options,error) {
            if(tag!=="choices:"+win.instanceId+":"+win.pickUid)return
            win.choices=options
            versions.currentIndex=options.length?0:-1
            win.pickStatus=error || (options.length ? qsTr("%1 versions disponibles").arg(options.length) : qsTr("Aucune version compatible"))
        }
    }

    component LabelText: Text {
        color: Theme.textPrimary
        font.family: Theme.fontBody
        font.pixelSize: 14
        elide: Text.ElideRight
        textFormat: Text.PlainText
    }
    component Caption: LabelText {
        font.family: Theme.fontMono
        font.pixelSize: 16
        font.letterSpacing: 1
        color: Theme.textDim
    }
    component Field: TextField {
        color: Theme.textPrimary
        placeholderTextColor: Theme.textDim
        font.family: Theme.fontBody
        font.pixelSize: 14
        selectionColor: Theme.accentRing
        selectedTextColor: Theme.textPrimary
        leftPadding: 12
        implicitHeight: 36
        background: Rectangle {
            radius: Theme.radiusMd
            color: Theme.bgSurface
            border.color: parent.activeFocus ? Theme.accentRing : Theme.borderSubtle
        }
    }
    component Btn: Button {
        id: b
        property string symbol: ""
        property bool primary: false
        property bool danger: false
        property color tint: danger?Theme.accentRed:primary?Theme.accentStrong:Theme.textPrimary
        implicitHeight: 36
        padding: 10
        opacity: enabled?1:0.42
        hoverEnabled: true
        background: Rectangle {
            radius: Theme.radiusMd
            color: b.primary ? (b.hovered?Theme.accentRing:Theme.accentSoft) : (b.down||b.hovered?Theme.bgInput:Theme.bgElevated)
            border.color: b.primary||b.visualFocus ? Theme.accentRing : b.hovered?Theme.border:Theme.borderSubtle
        }
        contentItem: RowLayout {
            spacing: 7
            Item { Layout.fillWidth: true }
            C.Icon { visible: b.symbol!==""; name: b.symbol; color: b.tint; size: 15 }
            LabelText { text: b.text; color: b.tint; visible: b.text!==""; font.pixelSize: 13; font.bold: b.primary }
            Item { Layout.fillWidth: true }
        }
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; acceptedButtons: Qt.NoButton }
    }
    component Panel: Rectangle { radius: Theme.radiusLg; color: Theme.bgSurface; border.color: Theme.borderSubtle }
    component MenuRow: ItemDelegate {
        id: menuRow
        property bool chosen: false
        property string symbol: ""
        hoverEnabled: true
        implicitHeight: 38
        contentItem: RowLayout {
            spacing: 10
            C.Icon { name: menuRow.symbol; visible: name!==""; size: 16; color: menuRow.chosen?Theme.accentStrong:Theme.textMuted }
            LabelText { text: menuRow.text; Layout.fillWidth: true; color: menuRow.chosen?Theme.accentStrong:Theme.textPrimary; font.bold: menuRow.chosen }
        }
        background: Rectangle {
            radius: Theme.radiusMd
            color: menuRow.chosen?Theme.accentSoft:menuRow.hovered?Theme.bgElevated:"transparent"
            border.color: menuRow.chosen||menuRow.visualFocus?Theme.accentRing:"transparent"
        }
    }
    ColumnLayout {
        anchors.fill: parent
        spacing: 0
        C.Titlebar { Layout.fillWidth: true; window: win; subtitle: qsTr("ÉDITER L’INSTANCE") }
        Rectangle {
            Layout.fillWidth: true; Layout.preferredHeight: 78; color: Theme.bgSurface
            RowLayout {
                anchors.fill: parent; anchors.leftMargin: 20; anchors.rightMargin: 20; spacing: 14
                Btn { symbol: "arrow-left"; Accessible.name: qsTr("Retour"); onClicked: win.close() }
                Rectangle {
                    implicitWidth: 46; implicitHeight: 46; color: Theme.bgElevated; radius: Theme.radiusMd; border.color: Theme.borderSubtle
                    Image { anchors.centerIn: parent; width: 32; height: 32; smooth: false; source: win.visible?(win.info.packCover||"image://mmcicon/"+(win.info.iconKey||"default")):"" }
                }
                ColumnLayout {
                    Layout.fillWidth: true; spacing: 2
                    LabelText { text: win.info.name||""; font.pixelSize: 21; font.bold: true; Layout.fillWidth: true }
                    LabelText { text: win.info.mcVersion||""; color: Theme.textDim; font.pixelSize: 13 }
                }
                Btn { text: qsTr("Dossier"); symbol: "folder"; onClicked: App.openFolder("game:"+win.instanceId) }
                Btn { text: win.busy?qsTr("En cours"):qsTr("Jouer"); symbol: "play"; primary: true; implicitWidth: 120
                    enabled: !win.busy
                    onClicked: { win.close(); App.launchInstance(win.instanceId) }
                }
            }
        }
        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.borderSubtle }
        RowLayout {
            Layout.fillWidth: true; Layout.fillHeight: true; spacing: 0
            Rectangle {
                Layout.preferredWidth: 198; Layout.fillHeight: true; color: Theme.bgSurface
                ListView {
                    anchors.fill: parent; anchors.margins: 12; spacing: 4; clip: true
                    model: win.pages
                    delegate: MenuRow {
                        required property var modelData
                        width: ListView.view.width; height: 37
                        text: modelData[2]; symbol: modelData[1]; chosen: win.page===modelData[0]
                        onClicked: win.navigate(modelData[0])
                    }
                    ScrollBar.vertical: ScrollBar {}
                }
            }
            Rectangle { Layout.fillHeight: true; implicitWidth: 1; color: Theme.borderSubtle }
            ColumnLayout {
                Layout.fillHeight: true; Layout.fillWidth: true; Layout.margins: 22; spacing: 16
                RowLayout {
                    Layout.fillWidth: true; spacing: 10
                    LabelText {
                        text: {for(var i=0;i<win.pages.length;i++)if(win.page===win.pages[i][0])return win.pages[i][2];return ""}
                        Layout.fillWidth: true; font.bold: true; font.pixelSize: 22
                    }
                    Field { id: filter; visible: win.listPage; placeholderText: qsTr("Rechercher…"); Layout.preferredWidth: 185 }
                    Btn { visible: win.mods; text: qsTr("Ajouter"); symbol: "plus"; enabled: !win.busy; onClicked: win.files("add") }
                    Btn { visible: win.listPage&&!win.versionPage; text: qsTr("Dossier"); symbol: "folder"
                        onClicked: win.page==="servers"?App.openFolder("game:"+win.instanceId):win.files("open") }
                    Btn { visible: win.listPage; text: qsTr("Actualiser"); onClicked: { if (win.mods) App.clearModPreviews(); win.refresh() } }
                }
                RowLayout {
                    visible: win.listPage
                    Layout.fillWidth: true; Layout.fillHeight: true; spacing: 14
                    Panel {
                        Layout.fillWidth: true; Layout.preferredWidth: 450; Layout.fillHeight: true
                        ColumnLayout {
                            anchors.fill: parent; anchors.margins: 12; spacing: 6
                            RowLayout {
                                Layout.fillWidth: true; Layout.leftMargin: 10; Layout.rightMargin: 10; Layout.preferredHeight: 26
                                Caption { text: win.versionPage?qsTr("COMPOSANTS"):qsTr("NOM"); Layout.fillWidth: true }
                                Caption { text: win.versionPage?qsTr("VERSION"):win.page==="servers"?qsTr("ADRESSE"):qsTr("MODIFIÉ LE") }
                            }
                            Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.borderSubtle }
                            ListView {
                                id: entries
                                Layout.fillWidth: true; Layout.fillHeight: true; clip: true; spacing: 4
                                model: win.rows
                                delegate: ItemDelegate {
                                    id: entry
                                    required property var modelData
                                    required property int index
                                    readonly property var preview: modelData.archive ? App.editorPreview(win.instanceId, win.page, modelData.file, modelData.cacheKey || "") : ({})
                                    readonly property string title: preview.title || modelData.name
                                    readonly property string secondary: !win.mods ? "" : [preview.version, preview.title ? modelData.name : ""].filter(Boolean).join("  ·  ")
                                    property bool selected: win.versionPage&&win.selected===index
                                    width: ListView.view.width
                                    visible: (title+" "+secondary+" "+modelData.detail).toLowerCase().indexOf(filter.text.toLowerCase())>=0
                                    height: visible ? (win.page === "screenshots" ? 76 : win.previewIcon ? 62 : 48) : 0
                                    hoverEnabled: true
                                    onClicked: {
                                        win.selected = index
                                        if (win.page === "screenshots" && modelData.preview) {
                                            fullImage.source = modelData.preview
                                            screenshotPreview.open()
                                        }
                                    }
                                    contentItem: RowLayout {
                                        spacing: 10
                                        CheckBox {
                                            id: check
                                            visible: win.mods||win.versionPage
                                            enabled: !win.busy&&(win.mods||entry.modelData.loader===true)
                                            checked: entry.modelData.active===true
                                            padding: 0
                                            indicator: Rectangle {
                                                implicitWidth: 18; implicitHeight: 18; radius: 5
                                                color: check.checked?Theme.accentSoft:Theme.bgInput
                                                border.color: check.checked?Theme.accentRing:Theme.border
                                                C.Icon { anchors.centerIn: parent; name: "check"; size: 13; color: Theme.accentStrong; visible: check.checked }
                                            }
                                            onClicked: win.mods?win.files("toggle",entry.modelData.file):win.action("toggle",entry.modelData.uid)
                                        }
                                        Item {
                                            visible: win.previewIcon !== ""
                                            Layout.preferredHeight: win.page === "screenshots" ? 58 : 44
                                            Layout.preferredWidth: win.page === "screenshots" ? 104 : 44
                                            C.Icon {
                                                anchors.centerIn: parent
                                                visible: thumbnail.status !== Image.Ready
                                                name: win.previewIcon
                                                color: Theme.textDim
                                                size: 21
                                            }
                                            Image {
                                                id: thumbnail
                                                anchors.fill: parent
                                                asynchronous: true
                                                cache: false
                                                fillMode: Image.PreserveAspectFit
                                                smooth: win.mods || win.page === "screenshots"
                                                sourceSize: win.page === "screenshots" ? Qt.size(208, 116) : Qt.size(88, 88)
                                                source: !parent.visible ? "" : entry.modelData.archive
                                                    ? entry.preview.icon || ""
                                                    : (entry.modelData.preview || "")
                                            }
                                        }
                                        Item {
                                            Layout.fillWidth: true
                                            implicitHeight: titleLabel.implicitHeight
                                            LabelText {
                                                id: titleLabel
                                                text: entry.title
                                                width: entry.secondary ? Math.min(implicitWidth, parent.width * 0.53) : parent.width
                                                font.bold: entry.selected
                                            }
                                            LabelText {
                                                visible: entry.secondary !== ""
                                                text: entry.secondary
                                                anchors.left: titleLabel.right
                                                anchors.leftMargin: 9
                                                anchors.right: parent.right
                                                anchors.baseline: titleLabel.baseline
                                                color: "#a6a6aa"
                                                font.pixelSize: 12
                                                elide: Text.ElideMiddle
                                            }
                                        }
                                        LabelText { text: entry.modelData.detail; color: Theme.textMuted; font.pixelSize: 13; Layout.maximumWidth: entry.width*0.52 }
                                    }
                                    background: Rectangle {
                                        radius: Theme.radiusMd
                                        color: entry.selected?Theme.accentSoft:entry.hovered?Theme.bgElevated:"transparent"
                                        border.color: entry.selected?Theme.accentRing:"transparent"
                                    }
                                }
                                ScrollBar.vertical: ScrollBar {}
                                LabelText { anchors.centerIn: parent; visible: !entries.count; text: qsTr("Aucun élément"); color: Theme.textDim }
                            }
                            RowLayout {
                                visible: win.versionPage; spacing: 6
                                Btn { text: qsTr("Changer la version"); Layout.fillWidth: true; Layout.preferredWidth: 160; enabled: !win.busy&&(win.current.loader===true||win.current.uid==="net.minecraft"); onClicked: win.choose(win.current.uid) }
                                Btn { text: "↑"; Accessible.name: qsTr("Monter"); enabled: !win.busy&&win.selected>0; onClicked: win.action("up",win.current.uid) }
                                Btn { text: "↓"; Accessible.name: qsTr("Descendre"); enabled: !win.busy&&win.selected+1<win.rows.length; onClicked: win.action("down",win.current.uid) }
                                Btn { symbol: "trash"; danger: true; Accessible.name: qsTr("Retirer"); enabled: !win.busy&&win.current.loader===true; onClicked: confirm.open() }
                            }
                        }
                    }
                    ColumnLayout {
                        visible: win.versionPage; Layout.minimumWidth: 202; Layout.maximumWidth: 202; Layout.fillHeight: true; spacing: 12
                        Panel {
                            Layout.fillWidth: true; implicitHeight: loadButtons.implicitHeight+28
                            ColumnLayout {
                                id: loadButtons
                                anchors.fill: parent; anchors.margins: 14; spacing: 8
                                Caption { text: qsTr("CHARGEURS"); Layout.bottomMargin: 4 }
                                Repeater {
                                    model: win.loaders
                                    Btn {
                                        required property var modelData
                                        property bool installed: win.info.loader===modelData[0]
                                        text: modelData[0]; symbol: installed?"check":"plus"
                                        primary: installed; Layout.fillWidth: true
                                        enabled: !win.busy&&modelData[2]&&(installed||win.info.loader==="Vanilla")
                                        onClicked: win.choose(modelData[1])
                                    }
                                }
                            }
                        }
                        Btn { text: qsTr("Installer des mods"); symbol: "mods"; Layout.fillWidth: true; onClicked: win.navigate("mods") }
                        Btn { text: qsTr("Bibliothèques"); symbol: "folder"; Layout.fillWidth: true; onClicked: win.files("libraries") }
                        Item { Layout.fillHeight: true }
                        Btn { text: qsTr("Tout télécharger"); primary: true; Layout.fillWidth: true; enabled: !win.busy; onClicked: win.action("prepare") }
                    }
                }
                ScrollView {
                    visible: win.page==="notes"; Layout.fillWidth: true; Layout.fillHeight: true
                    TextArea { id: notes; implicitWidth: 320; color: Theme.textPrimary; font.family: Theme.fontBody; font.pixelSize: 14; wrapMode: TextEdit.Wrap; padding: 14; background: Panel {} }
                }
                Btn { text: qsTr("Enregistrer"); primary: true; enabled: !win.busy; visible: win.page==="notes"; onClicked: if(win.action("notes",notes.text))App.notification("ok",qsTr("Notes enregistrées.")) }
                ScrollView {
                    visible: win.page==="console"; Layout.fillWidth: true; Layout.fillHeight: true
                    TextArea { id: journal; implicitWidth: 320; readOnly: true; color: Theme.textPrimary; font.family: "monospace"; font.pixelSize: 12; wrapMode: TextEdit.Wrap; background: Panel {} }
                }
                Timer {
                    running: win.visible&&win.page==="console"; interval: 1000; repeat: true
                    onTriggered: { var t=App.editorText(win.instanceId,false);if(journal.text!==t){journal.text=t;journal.cursorPosition=t.length} }
                }
                ColumnLayout {
                    visible: win.page==="settings"; Layout.fillWidth: true; Layout.fillHeight: true; spacing: 12
                    Caption { text: qsTr("NOM DE L’INSTANCE") }
                    RowLayout {
                        Field { id: instanceName; Layout.fillWidth: true }
                        Btn { text: qsTr("Renommer"); primary: true; enabled: !win.busy&&instanceName.text.trim().length>0; onClicked: win.action("edit",instanceName.text) }
                    }
                    Caption { text: qsTr("JAVA DE L’INSTANCE"); Layout.topMargin: 12 }
                    RowLayout {
                        Field { id: javaPath; Layout.fillWidth: true; placeholderText: qsTr("Automatique") }
                        Btn { text: qsTr("Parcourir…"); symbol: "folder"; onClicked: { var p=App.browseForJava(); if(p)javaPath.text=p } }
                    }
                    LabelText { text: qsTr("Le chemin Java des réglages généraux reste prioritaire s’il est renseigné."); color: Theme.textDim; font.pixelSize: 13; Layout.fillWidth: true }
                    Caption { text: qsTr("MÉMOIRE MAXIMALE (MO)"); Layout.topMargin: 12 }
                    Field { id: ram; Layout.fillWidth: true; placeholderText: qsTr("Utiliser les réglages généraux"); validator: IntValidator { bottom: 512; top: 65536 } }
                    RowLayout {
                        Btn { text: qsTr("Enregistrer"); primary: true; enabled: !win.busy
                            onClicked: if(win.action("runtime",javaPath.text.trim(),ram.text))App.notification("ok",qsTr("Réglages enregistrés.")) }
                        Btn { text: qsTr("Ouvrir instance.cfg"); symbol: "gear"; onClicked: win.files("settings") }
                    }
                    Item { Layout.fillHeight: true }
                }
            }
        }
    }
    Popup {
        id: picker
        anchors.centerIn: Overlay.overlay
        width: 450; height: Math.min(win.height-80,540)
        modal: true; padding: 20
        background: Panel { border.color: Theme.border }
        Overlay.modal: Rectangle { color: "#99000000" }
        contentItem: ColumnLayout {
            spacing: 12
            LabelText { text: qsTr("Version de ")+win.label(win.pickUid); font.bold: true; font.pixelSize: 20 }
            Field { id: findVersion; Layout.fillWidth: true; placeholderText: qsTr("Filtrer les versions…") }
            ListView {
                id: versions
                Layout.fillWidth: true; Layout.fillHeight: true; clip: true
                model: win.choices.filter(function(v){return v.toLowerCase().indexOf(findVersion.text.toLowerCase())>=0})
                delegate: MenuRow {
                    required property string modelData
                    required property int index
                    width: ListView.view.width-10; text: modelData; chosen: versions.currentIndex===index
                    onClicked: versions.currentIndex=index
                }
                ScrollBar.vertical: ScrollBar {}
            }
            LabelText { text: win.pickStatus; color: Theme.textDim; Layout.fillWidth: true; wrapMode: Text.Wrap }
            RowLayout {
                Item { Layout.fillWidth: true }
                Btn { text: qsTr("Annuler"); onClicked: picker.close() }
                Btn { text: qsTr("Appliquer"); primary: true; enabled: versions.currentIndex>=0&&versions.count>0
                    onClicked: if(win.action("set",win.pickUid,versions.model[versions.currentIndex]))picker.close() }
            }
        }
    }
    Popup {
        id: confirm
        anchors.centerIn: Overlay.overlay; modal: true; padding: 20
        background: Panel { border.color: Theme.border }
        contentItem: ColumnLayout {
            spacing: 16
            LabelText { text: qsTr("Retirer %1 de cette instance ?").arg(win.current.name||""); font.bold: true }
            RowLayout {
                Btn { text: qsTr("Annuler"); onClicked: confirm.close() }
                Btn { text: qsTr("Retirer"); danger: true; onClicked: { win.action("remove",win.current.uid);confirm.close() } }
            }
        }
    }
    C.Toast { visible: win.visible }
    C.WindowEdges { host: win }
}

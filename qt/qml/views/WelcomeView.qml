// SPDX-License-Identifier: Apache-2.0
// First-launch welcome screen. Offline account creation is the only path here;
// Microsoft accounts are added later from the Comptes page.

import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15

import BerserkMC.Ui 1.0
import "../components"

Rectangle {
    id: page
    color: Theme.bgBase

    readonly property string viewTitle: "BIENVENUE"

    signal offlineAccountCreated(string playerName, string skinKey, string skinVariant, int maxRam)

    property int step: 1 // 1: pseudo+skin, 2: RAM

    property int maxRam: 4096

    Component.onCompleted: {
        if (typeof App !== "undefined") {
            var storedRam = App.getSetting("MaxMemAlloc", 1024)
            maxRam = (storedRam <= 1024) ? 4096 : storedRam
            if (maxRam < 512) maxRam = 4096
        }
    }

    function nextStep() {
        if (step < 2) step = step + 1
    }

    function prevStep() {
        if (step > 1) step = step - 1
    }

    ColumnLayout {
        anchors.centerIn: parent
        width: 460
        spacing: 14

        Item {
            Layout.alignment: Qt.AlignHCenter
            implicitWidth: 96
            implicitHeight: 96
            Image {
                id: logo
                anchors.fill: parent
                source: "qrc:/logo.png"
                sourceSize.width: 192; sourceSize.height: 192
                fillMode: Image.PreserveAspectFit
                smooth: true
            }
        }

        Text {
            Layout.alignment: Qt.AlignHCenter
            text: qsTr("Configuration rapide")
            color: Theme.textPrimary
            font.family: Theme.fontBody
            font.pointSize: 22
            font.weight: Font.Bold
            font.letterSpacing: -0.3
        }

        Text {
            Layout.alignment: Qt.AlignHCenter
            color: Theme.textMuted
            font.family: Theme.fontBody
            font.pointSize: 10
            text: step === 1 ? qsTr("Étape 1/2 — Pseudo et apparence") : qsTr("Étape 2/2 — Mémoire vive")
        }

        Item { height: 6 }

        // Step 1: Pseudo + Skin
        ColumnLayout {
            visible: step === 1
            Layout.fillWidth: true
            spacing: 10
            Text {
                text: qsTr("PSEUDO EN JEU")
                color: Theme.textDim
                font.family: Theme.fontBody
                font.pointSize: 9
                font.letterSpacing: 1
                font.weight: Font.DemiBold
            }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 44
                radius: Theme.radiusMd
                color: Theme.bgInput
                border.color: nameInput.activeFocus ? Theme.accentRing : Theme.borderSubtle
                border.width: 1
                TextField {
                    id: nameInput
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    placeholderText: qsTr("Pseudo")
                    placeholderTextColor: Theme.textDim
                    color: Theme.textPrimary
                    font.family: Theme.fontBody
                    font.pointSize: 12
                    maximumLength: 16
                    background: null
                    verticalAlignment: TextInput.AlignVCenter
                    validator: RegExpValidator { regExp: /^[a-zA-Z0-9_]{0,16}$/ }
                    focus: true
                }
            }
            Text {
                Layout.fillWidth: true
                text: nameInput.text.length === 0 ? qsTr("3 à 16 caractères") : (nameInput.text.length < 3 ? qsTr("Encore %1…").arg(3 - nameInput.text.length) : qsTr("✓ OK"))
                color: nameInput.text.length >= 3 ? Theme.accentStrong : Theme.textDim
                font.family: Theme.fontBody
                font.pointSize: 9
            }
            SkinPicker {
                id: createSkin
                Layout.fillWidth: true
                showNone: true
                selectedKey: "Steve"
                selectedVariant: "classic"
            }
            Row {
                Layout.alignment: Qt.AlignRight
                spacing: 8
                IconButton { variant: "primary"; text: qsTr("Suivant"); enabled: nameInput.text.length >= 3; onClicked: nextStep() }
            }
        }

        // Step 2: RAM
        ColumnLayout {
            visible: step === 2
            Layout.fillWidth: true
            spacing: 10
            Text {
                text: qsTr("ALLOCATION RAM")
                color: Theme.textDim
                font.family: Theme.fontBody
                font.pointSize: 9
                font.letterSpacing: 1
                font.weight: Font.DemiBold
            }
            RowLayout {
                Layout.fillWidth: true
                Text {
                    text: page.maxRam + " " + qsTr("Mo")
                    color: Theme.textPrimary
                    font.family: Theme.fontMono
                    font.pointSize: 11
                    font.weight: Font.DemiBold
                }
                Item { Layout.fillWidth: true }
                Text {
                    text: qsTr("Recommandé : 4096 Mo")
                    color: Theme.textMuted
                    font.family: Theme.fontBody
                    font.pointSize: 9
                }
            }
            Slider {
                id: ramSlider
                Layout.fillWidth: true
                from: 512
                to: Math.max(4096, (typeof App !== "undefined" ? App.systemRamMB() : 16384))
                stepSize: 256
                value: page.maxRam
                onMoved: page.maxRam = value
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
                text: qsTr("Pour la majorité des instances, 4–6 Go suffisent. Plus n'est pas forcément mieux.")
                color: Theme.textMuted
                font.family: Theme.fontBody
                font.pointSize: 9
                wrapMode: Text.WordWrap
            }
            Row {
                Layout.alignment: Qt.AlignRight
                spacing: 8
                IconButton { variant: "ghost"; text: qsTr("Retour"); onClicked: prevStep() }
                IconButton {
                    variant: "primary"
                    text: qsTr("Terminer")
                    enabled: nameInput.text.length >= 3
                    onClicked: page.offlineAccountCreated(nameInput.text, createSkin.selectedKey, createSkin.selectedVariant, page.maxRam)
                }
            }
        }
    }
}

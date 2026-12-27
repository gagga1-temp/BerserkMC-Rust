// SPDX-License-Identifier: Apache-2.0
// BerserkMC theme tokens — mirrors _mockups/shared.css. Single source of truth
// consumed by every QML view.

pragma Singleton

import QtQuick 2.15

QtObject {
    id: theme

    // ===== Backgrounds =====
    readonly property color bgBase:      Qt.rgba(12/255, 12/255, 14/255, 1)
    readonly property color bgSurface:   Qt.hsla(0,    0,     0.10, 1)
    readonly property color bgElevated:  Qt.hsla(0,    0,     0.15, 1)
    readonly property color bgInput:     Qt.hsla(0,    0,     0.23, 1)
    readonly property color bgInputOff:  Qt.hsla(0,    0,     0.20, 1)
    readonly property color titlebar:    "#161618"
    readonly property color titlebarBorder: "#2a2a30"

    // ===== Borders =====
    readonly property color border:         Qt.hsla(180/360, 0.67, 0.99, 0.20)
    readonly property color borderFocus:    Qt.hsla(180/360, 0.67, 0.99, 0.30)
    readonly property color borderSubtle:   Qt.hsla(180/360, 0.67, 0.99, 0.10)

    // ===== Text =====
    readonly property color textPrimary:  Qt.hsla(180/360, 0.67, 0.99, 0.90)
    readonly property color textMuted:    Qt.hsla(180/360, 0.67, 0.99, 0.75)
    readonly property color textDim:      Qt.hsla(180/360, 0.67, 0.99, 0.50)

    // La couleur doit être prête avant la création des contrôles animés.
    property string accentHex: typeof App !== "undefined" ? App.getSetting("AccentHex", "") || "" : ""
    readonly property color accentBase: /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.test(accentHex)
                                        ? (accentHex.charAt(0) === "#" ? accentHex : "#" + accentHex)
                                        : Qt.hsla(129/360, 0.77, 0.43, 1)
    readonly property color accent:       Qt.rgba(accentBase.r, accentBase.g, accentBase.b, 0.75)
    readonly property color accentStrong: Qt.rgba(accentBase.r, accentBase.g, accentBase.b, 0.92)
    readonly property color accentSoft:   Qt.rgba(accentBase.r, accentBase.g, accentBase.b, 0.15)
    readonly property color accentRing:   Qt.rgba(accentBase.r, accentBase.g, accentBase.b, 0.35)

    readonly property color accentYellow: Qt.hsla( 41/360, 0.99, 0.59, 0.75)
    readonly property color accentRed:    Qt.hsla(  4/360, 1.00, 0.71, 0.75)

    // ===== Radius =====
    readonly property real radiusSm:  6
    readonly property real radiusMd:  10
    readonly property real radiusLg:  14

    // ===== Spacing scale =====
    readonly property real space1:  4
    readonly property real space2:  8
    readonly property real space3:  12
    readonly property real space4:  16
    readonly property real space5:  24
    readonly property real space6:  32

    // ===== Typography =====
    readonly property string fontBody:   "Geist"
    readonly property string fontBrand:  "Caveat"
    readonly property string fontMono:   "Geist Mono"

    readonly property int fontSizeXs:    11
    readonly property int fontSizeSm:    13
    readonly property int fontSizeMd:    14
    readonly property int fontSizeLg:    16
    readonly property int fontSizeXl:    20
    readonly property int fontSizeBrand: 24
    readonly property int fontSize2xl:   28

    readonly property int weightLight:  400
    readonly property int weightMedium: 600
    readonly property int weightHeavy:  800

    // ===== Motion =====
    // Non-readonly so the Settings "Animations" toggle can zero them at runtime.
    property int durFast:   140
    property int durMd:     220
    property int durSlow:   400
    // Easing alias used by Behaviors throughout
    readonly property int easing:    Easing.OutCubic
}

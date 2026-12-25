/* Copyright 2025 Petr Mrázek
 *
 * This source is subject to the Microsoft Permissive License (MS-PL).
 * Please see the COPYING.md file for more information.
 */
#pragma once

#include <QImage>
#include <QString>
#include <QByteArray>


namespace Skins {

enum class Model
{
    Classic,
    Slim,
};

class SkinData
{
public:
    SkinData() = default;
    SkinData(const QByteArray& data, const QImage& texture, const QString& textureID): data(data), texture(texture), textureID(textureID) {}

    QByteArray data;
    QImage texture;
    QString textureID;
    const QImage& getListTexture(Model model) const;
private:
    mutable QImage preview;
};

enum class Texture: int
{
    Skin = 0,
    Cape = 1,
};

struct Rectangle {
    Rectangle(float x, float y, float w, float h, bool flipY = false, bool flipX = false) : x(x), y(y), w(w), h(h), flipY(flipY), flipX(flipX) {};

    float x;
    float y;
    float w;
    float h;
    bool flipY = false;
    bool flipX = false;
};

struct TextureMapping {
    // texture mappings
    Rectangle left;
    Rectangle right;
    Rectangle top;
    Rectangle bottom;
    Rectangle front;
    Rectangle back;
    Texture material;
    bool transparent;
};

}

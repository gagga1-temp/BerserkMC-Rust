// SPDX-License-Identifier: Apache-2.0
#include <QDataStream>
#include <QBuffer>

static QString embeddedPreview(QByteArray png){
    QBuffer buffer(&png);
    buffer.open(QIODevice::ReadOnly);
    QImageReader reader(&buffer,"png");
    const auto size=reader.size();
    if(size.isEmpty()||size.width()>2048||size.height()>2048)return {};
    return "data:image/png;base64,"+QString::fromLatin1(png.toBase64());
}

QVariantMap Bridge::editorPreview(QString id,QString page,QString name,QString cacheKey){
    if(!cacheKey.isEmpty()){
        if(auto cached=modPreviews.object(cacheKey))return *cached;
    }
    auto info=call({"packIcon",id,page,name}).toMap();
    auto encoded=info.value("icon").toByteArray();
    info["icon"]=encoded.isEmpty()?QString():embeddedPreview(QByteArray::fromBase64(encoded));
    if(!cacheKey.isEmpty() && !info.isEmpty()){
        int cost=512+2*(cacheKey.size()+info["icon"].toString().size()+
                        info["title"].toString().size()+info["version"].toString().size());
        modPreviews.insert(cacheKey,new QVariantMap(info),cost);
    }
    return info;
}

static void readServers(QVariantList &list,const QString &game){
    QFile file(game+"/servers.dat");
    if(!file.open(QFile::ReadOnly))return;
    // Liste NBT non compressée de Minecraft. Lecture seule, aucune réécriture des tags inconnus.
    QDataStream in(&file);
    auto string=[&]{
        quint16 length=0; in>>length;
        QByteArray b(length,0);
        if(in.readRawData(b.data(),length)!=length)return QString();
        return QString::fromUtf8(b);
    };
    quint8 tag=0;in>>tag;
    if(tag!=10)return;
    string(); in>>tag;
    if(tag!=9||string()!="servers")return;
    qint32 count=0;in>>tag>>count;
    if(tag!=10||count>10000)return;
    for(int n=0;n<count && in.status()==QDataStream::Ok;++n){
        QString name,ip;
        QByteArray icon;
        while(true){
            in>>tag;
            if(in.status()!=QDataStream::Ok)return;
            if(tag==0)break;
            auto key=string();
            if(tag==8){
                auto value=string();
                if(key=="icon"){
                    if(value.startsWith("data:image/png;base64,"))value.remove(0,22);
                    icon=QByteArray::fromBase64(value.toLatin1());
                }
                if(key=="ip")ip=value;
                if(key=="name")name=value;
            }else if(tag==1)in.skipRawData(1);
            else if(tag==7){
                qint32 len=0;in>>len;
                if(len<0||len>file.bytesAvailable())return;
                if(key=="icon"&&len<=65536){
                    icon.resize(len);
                    if(in.readRawData(icon.data(),len)!=len)return;
                }else in.skipRawData(len);
            }
            else return;
        }
        list.append(QVariantMap{{"name",name},{"detail",ip},{"preview",icon.isEmpty()?QString():embeddedPreview(icon)}});
    }
}

static QString editorFolder(const QVariantMap &item,const QString &page){
    if(item.isEmpty())return {};
    const QStringList folders={"mods","coremods","texturepacks","resourcepacks","shaderpacks","saves","screenshots","logs"};
    if(!folders.contains(page))return {};
    return QDir(item["gameDir"].toString()).filePath(page);
}

QVariantList Bridge::editorRows(QString id,QString page){
    QVariantList list;
    auto item=instance(id);
    if(item.isEmpty())return list;
    if(page=="version"){
        QFile f(item["dir"].toString()+"/mmc-pack.json");
        if(!f.open(QFile::ReadOnly)){emit notification("error",f.errorString());return list;}
        const QMap<QString,QString> names={{"org.lwjgl","LWJGL 2"},{"org.lwjgl3","LWJGL 3"},{"net.minecraft","Minecraft"},{"net.minecraftforge","Forge"},{"net.neoforged","NeoForge"},{"net.fabricmc.fabric-loader","Fabric"},{"org.quiltmc.quilt-loader","Quilt"}};
        for(auto e:QJsonDocument::fromJson(f.readAll()).object()["components"].toArray()){
            auto o=e.toObject();
            auto key=o["uid"].toString();
            auto value=o["version"].toString(o["cachedVersion"].toString());
            bool loader=names.contains(key)&&!key.startsWith("org.lwjgl")&&key!="net.minecraft";
            list.append(QVariantMap{{"name",names.value(key,o["cachedName"].toString(key))},{"uid",key},
                {"detail",value.isEmpty()?tr("Automatique"):value},{"active",!o["disabled"].toBool()},{"loader",loader}});
        }
    }else if(page=="servers"){
        readServers(list,item["gameDir"].toString());
    }else{
        auto dir=editorFolder(item,page);
        if(dir.isEmpty())return list;
        bool mods=page=="mods"||page=="coremods";
        static const QRegularExpression modFile(R"(\.(jar|zip|litemod)(\.disabled)?$)",QRegularExpression::CaseInsensitiveOption);
        for(auto f:QDir(dir).entryInfoList(QDir::AllEntries|QDir::NoDotAndDotDot,QDir::Name)){
            auto name=f.fileName();
            if(mods&&!name.contains(modFile))continue;
            bool off=mods&&name.endsWith(".disabled");
            QVariantMap row{{"name",off?name.left(name.size()-9):name},{"file",name},{"active",!off},
                {"detail",f.lastModified().toString("dd/MM/yyyy  HH:mm")}};
            QString preview;
            if(mods){
                row["archive"]=true;
                row["cacheKey"]=f.absoluteFilePath()+"|"+QString::number(f.size())+"|"+
                                QString::number(f.lastModified().toMSecsSinceEpoch());
            }
            else if(page=="texturepacks"||page=="resourcepacks"){
                if(f.isDir())preview=QDir(f.filePath()).filePath("pack.png");
                else if(name.endsWith(".zip",Qt::CaseInsensitive))row["archive"]=true;
            }else if(page=="saves"&&f.isDir()){
                preview=QDir(f.filePath()).filePath("icon.png");
            }else if(page=="screenshots"&&f.isFile()){
                preview=f.filePath();
            }
            if(!preview.isEmpty()&&QFileInfo(preview).isFile())
                row["preview"]=QUrl::fromLocalFile(preview).toString(QUrl::FullyEncoded);
            list.append(row);
        }
    }
    return list;
}

QString Bridge::editorText(QString id,bool notes){
    auto item=instance(id);
    if(item.isEmpty())return {};
    QFile f(item["dir"].toString()+(notes?"/notes.txt":"/berserk.log"));
    if(!f.open(QFile::ReadOnly))return {};
    if(!notes&&f.size()>65536)f.seek(f.size()-65536);
    return QString::fromUtf8(f.readAll());
}

bool Bridge::editorAction(QString id,QString op,QString arg,QString value){
    if(instance(id).isEmpty())return false;
    bool ok=false;
    if(op=="runtime")ok=call({op,id,arg,value}).toBool();
    else if(op=="choices"||op=="notes"||op=="edit"||op=="prepare")ok=call({op,id,arg}).toBool();
    else if(QStringList{"up","down","set","remove","toggle"}.contains(op))ok=call({"component",id,op,arg,value}).toBool();
    if(ok&&op=="prepare"){running.append(id);emit runningInstancesChanged();}
    if(ok&&op!="choices"&&op!="prepare")reloadInstances();
    return ok;
}

void Bridge::editorFiles(QString id,QString page,QString action,QString name){
    auto item=instance(id);
    if(item.isEmpty())return;
    if(action=="libraries"){showFolder(root.filePath("libraries"));return;}
    if(action=="settings"){QDesktopServices::openUrl(QUrl::fromLocalFile(item["dir"].toString()+"/instance.cfg"));return;}
    auto folder=editorFolder(item,page);
    if(folder.isEmpty())return;
    QDir dir(folder);
    if(action=="open"){showFolder(folder);return;}
    if(running.contains(id)||(page!="mods"&&page!="coremods"))return;
    if(action=="add"){
        if(!dir.mkpath(".")){emit notification("error",tr("Dossier inaccessible."));return;}
        for(auto path:QFileDialog::getOpenFileNames(nullptr,tr("Ajouter des mods"),{},"Mods (*.jar *.zip *.litemod)")){
            if(!QFile::copy(path,dir.filePath(QFileInfo(path).fileName())))
                emit notification("error",tr("Impossible de copier %1.").arg(QFileInfo(path).fileName()));
        }
    }else if(action=="toggle"&&QFileInfo(name).fileName()==name&&name.contains(QRegularExpression("\\.(jar|zip|litemod)(\\.disabled)?$",QRegularExpression::CaseInsensitiveOption))){
        if(!dir.rename(name,name.endsWith(".disabled")?name.left(name.size()-9):name+".disabled"))
            emit notification("error",tr("Impossible de modifier ce mod."));
    }
    reloadInstances();
}

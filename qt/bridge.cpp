// SPDX-License-Identifier: Apache-2.0
// Adaptateur Qt du moteur Rust. Les vues sont celles de BerserkMC.
#include <QApplication>
#include <QClipboard>
#include <QCache>
#include <QDateTime>
#include <QDesktopServices>
#include <QDir>
#include <QDirIterator>
#include <QFileDialog>
#include <QFontDatabase>
#include <QInputDialog>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonArray>
#include <QMessageBox>
#include <QPainter>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickImageProvider>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QRegularExpression>
#include <QTimer>
#include <QProcess>
#include <QPointer>
#include <QResource>
#include <QQuickItem>
#include <QImageReader>
#include <QLocale>
#include <QVBoxLayout>
#include <QListWidget>
#include <QPushButton>
#include <QPlainTextEdit>
#include "skins/TextureMappings.h"
#include "qr/QrCodeGenerator.h"
#ifdef Q_OS_WIN
#include <windows.h>
#else
#include <unistd.h>
#endif

extern "C" const char *rust_call(void *, const char *);

static QStringList bundled() {
    return {"Steve","Alex","Ari","Efe","Kai","Makena","Noor","Sunny","Zuri"};
}

#include <QTranslator>
#include <QRegularExpression>
class Translation : public QTranslator {
public:
    const QStringList codes{"fr","en","ru","ar"};
    int index=0;
    QJsonObject entries;
    QList<QPair<QString,QRegularExpression>> patterns;
    Translation(){
        QFile file(":/translations.json");
        if(file.open(QFile::ReadOnly))entries=QJsonDocument::fromJson(file.readAll()).object();
        for(const auto &key:entries.keys()){
            if(!key.contains("%1"))continue;
            auto re=QRegularExpression::escape(key);
            for(int i=1;i<=3;i++)re.replace(QRegularExpression::escape("%"+QString::number(i)),"(.+?)");
            patterns.append(qMakePair(key,QRegularExpression("^"+re+"$")));
        }
        std::sort(patterns.begin(),patterns.end(),[](const auto &a,const auto &b){return a.first.size()>b.first.size();});
    }
    QString message(const QString &text) const {
        if(!index||text.isEmpty())return text;
        if(text.endsWith(" Mo"))return text.left(text.size()-2)+message("Mo");
        if(entries.contains(text))return entries[text].toArray().at(index-1).toString();
        int split=text.indexOf(": ");
        if(split>0&&entries.contains(text.left(split)))
            return message(text.left(split))+": "+message(text.mid(split+2));
        int count=text.lastIndexOf(" · ");
        if(count>0&&entries.contains(text.left(count)))return message(text.left(count))+text.mid(count);
        for(const auto &rule:patterns){
            auto match=rule.second.match(text);
            if(!match.hasMatch())continue;
            auto out=entries[rule.first].toArray().at(index-1).toString();
            for(int i=match.lastCapturedIndex();i>0;--i)out.replace("%"+QString::number(i),match.captured(i));
            return out;
        }
        return text;
    }
    bool isEmpty() const override { return entries.isEmpty(); }
    QString translate(const char*,const char *source,const char* = nullptr,int = -1) const override {
        if(!index)return {};
        return entries.value(QString::fromUtf8(source)).toArray().at(index-1).toString();
    }
};

class Bridge : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString language READ language WRITE changeLanguage NOTIFY languageChanged)
    Translation translator;
    Q_PROPERTY(QVariantList accounts MEMBER accounts NOTIFY accountsChanged)
    Q_PROPERTY(QVariantList skins MEMBER skins NOTIFY skinsChanged)
    Q_PROPERTY(QVariantList instances MEMBER instances NOTIFY instancesChanged)
    Q_PROPERTY(QStringList runningInstances MEMBER running NOTIFY runningInstancesChanged)
    Q_PROPERTY(QString defaultPlayer READ player NOTIFY accountsChanged)
    Q_PROPERTY(QString defaultKind READ kind NOTIFY accountsChanged)
    Q_PROPERTY(QString defaultAccountId READ activeId NOTIFY accountsChanged)
    Q_PROPERTY(bool hasAccount READ hasAccount NOTIFY accountsChanged)
    void *state;
    QDir root;
    QTimer poll;
    QVariantList versions;
    QVariantMap filters;
    int projectRequest=0;
    QString installing;
    QList<QVariantMap> installs;
    QVariantMap progress;
    void startNext(){
        installing.clear();
        progress.clear();
        while(!installs.isEmpty()){
            auto query=installs.first();
            auto id=query.take("target").toString();
            if(call({"installProject",id,query}).toBool()){
                installing="install:"+id;
                progress={{"title",query["title"]},{"step",tr("Préparation…")},{"fraction",0.0},{"started",QDateTime::currentMSecsSinceEpoch()}};
                break;
            }
            installs.removeFirst();
        }
        emit installationChanged();
    }
    bool loading=false, requested=false;
    QHash<QString,QPointer<QDialog>> consoles;
public:
    QVariantList accounts,skins,instances;
    QStringList running;
    Bridge(void *s,const QString &dir):state(s),root(dir) {
        reloadAccounts();
        reloadSkins();
        reloadInstances();
        connect(&poll,&QTimer::timeout,this,&Bridge::drain);
        poll.start(120);
        QTimer::singleShot(1200,this,[this]{updateLauncher(false);});
    }
    QVariant call(const QVariantList &args) {
        auto data=QJsonDocument(QJsonArray::fromVariantList(args)).toJson(QJsonDocument::Compact);
        auto reply=QJsonDocument::fromJson(rust_call(state,data.constData())).object();
        if (reply.contains("error")) emit notification("error",translator.message(reply["error"].toString()));
        return reply["value"].toVariant();
    }
    void reloadAccounts(){accounts=call({"accounts"}).toList();emit accountsChanged();}
    void reloadInstances(){instances=call({"instances"}).toList();emit instancesChanged();}
    void reloadSkins(){
        skins.clear();
        auto add=[this](const QString &key,bool internal){
            skins.append(QVariantMap{{"key",key},{"name",key},{"internal",internal},{"slim",true},{"classic",true}});
        };
        for(auto name:bundled())add(name,true);
        for(auto file:QDir(skinsDirectory()).entryInfoList({"*.png"},QDir::Files,QDir::Name))
            if(!bundled().contains(file.completeBaseName()))add(file.completeBaseName(),false);
        emit skinsChanged();
    }
    QVariantMap account(const QString &id={}) const {
        for(auto a:accounts){
            const auto v=a.toMap();
            if(id.isEmpty()?v["isDefault"].toBool():v["internalId"].toString()==id)return v;
        }
        return {};
    }
    QVariantMap instance(const QString &id) const {
        for(auto a:instances)if(a.toMap()["id"].toString()==id)return a.toMap();
        return {};
    }
    QString player()const{return account()["displayName"].toString();}
    QString kind()const{return account()["kind"].toString();}
    QString activeId()const{return account()["internalId"].toString();}
    bool hasAccount()const{return !accounts.isEmpty();}
    QString skinsDirectory()const{return root.filePath("skins");}
    QString skinFile(const QString &name,bool slim) const{
        if(bundled().contains(name))return ":/skins/textures/"+name+(slim?"_Slim.png":"_Classic.png");
        if(QFileInfo(name).fileName()!=name||name.isEmpty())return {};
        return QDir(skinsDirectory()).filePath(name+".png");
    }
    QString icon(const QString &id) const{
        if(id=="default"||id=="logo"||id.isEmpty()||QFileInfo(id).fileName()!=id)return ":/logo.png";
        for(auto dir:{root.filePath("icons"),QString(":/icons")}){
            auto p=dir+"/"+id+".png";
            if(QFileInfo::exists(p))return p;
        }
        return ":/logo.png";
    }

    void drain(){
        for(auto entry:call({"poll"}).toList()){
            auto e=entry.toList();
            QString type=e.value(0).toString(),tag=e.value(1).toString();
            QVariant result=e.value(2);
            if(type=="code"){emit microsoftLoginVerification(tag,result.toString(),900);continue;}
            if(type=="connected"){reloadAccounts();emit microsoftLoginSucceeded(tag);continue;}
            if(type=="started"){
                emit notification("ok",tr("Jeu en cours."));
                if(getSetting("AutoCloseConsole",false).toBool())QCoreApplication::quit();
                continue;
            }
            if(result.type()==QVariant::String)result=translator.message(result.toString());
            if(type=="status"){
                if(tag=="login")emit microsoftLoginStatus(result.toString());
                else emit notification("info",result.toString());
                continue;
            }
            const bool ok=type=="ok";
            if(tag.startsWith("projects:")){
                emit projectsReady(tag,result.toMap(),ok?QString():result.toString());
                continue;
            }
            if(tag=="duplicate"&&type!="progress")startNext();
            else if(tag=="duplicate"||tag.startsWith("install:")){
                if(type=="progress"){
                    if(e.value(3).toDouble()>=progress["fraction"].toDouble()){
                        progress["step"]=result;
                        progress["fraction"]=e.value(3);
                        emit installationChanged();
                    }
                    continue;
                }
                installs.removeFirst();
                if(ok)reloadInstances();
                startNext();
                if(ok){
                    bool pack=tag=="install:";
                    emit projectInstalled(pack?result.toMap()["id"].toString():tag.mid(8),pack);
                    if(pack)result=translator.message(result.toMap()["message"].toString());
                }
            }
            if(tag.startsWith("choices:")){
                emit choicesReady(tag,result.toStringList(),ok?QString():result.toString());
                continue;
            }
            if(tag=="catalogue"){
                loading=false;
                if(ok){
                    versions.clear();
                    for(auto v:result.toList()){
                        auto map=v.toMap();
                        map["time"]=QDateTime::fromString(map.take("date").toString(),Qt::ISODate).toMSecsSinceEpoch();
                        versions.append(map);
                    }
                }
                emit versionListChanged();
            }else if(tag.startsWith("filter:")){
                if(ok)filters[tag.mid(7)]=QVariantMap{{"ok",true},{"all",false},{"versions",result}};
                emit versionListChanged();
            }else if(tag=="skin" && ok){reloadAccounts();
            }else if(tag=="login"){
                emit microsoftLoginRunningChanged(false);
                if(!ok)emit microsoftLoginFailed(result.toString());
                continue;
            }else if(tag.startsWith("game:")){
                const auto id=tag.mid(5);
                running.removeAll(id);
                emit runningInstancesChanged();
                reloadInstances();
            }else if(tag=="duplicate"||tag=="import")reloadInstances();
            if(!result.toString().isEmpty())emit notification(ok?"ok":"error",result.toString());
        }
    }

    QString language()const{return translator.codes.at(translator.index);}
    void changeLanguage(QString code){
        int i=translator.codes.indexOf(code);
        if(i<0||i==translator.index)return;
        setSetting("Language",code);
        applyLanguage(code);
    }
    void applyLanguage(QString code){
        translator.index=qMax(0,translator.codes.indexOf(code));
        QLocale locale(language());
        QLocale::setDefault(locale);
        QApplication::setLayoutDirection(locale.textDirection());
        emit languageChanged();
    }
    void initLanguage(){
        const auto saved=getSetting("Language","fr").toString();
        applyLanguage(saved);
        if(saved!=language())setSetting("Language",language());
        QCoreApplication::installTranslator(&translator);
    }
    Q_INVOKABLE QVariant getSetting(QString key,QVariant fallback){return call({"get",key,fallback});}
    Q_INVOKABLE void setSetting(QString key,QVariant val){call({"set",key,val});}
    Q_INVOKABLE QString launcherRoot(){return root.absolutePath();}
    Q_INVOKABLE QString launcherVersion(){return call({"version"}).toString();}
    Q_INVOKABLE int systemRamMB(){
        qint64 mb=4096;
#ifdef Q_OS_WIN
        MEMORYSTATUSEX m={};m.dwLength=sizeof(m);
        if(GlobalMemoryStatusEx(&m))mb=m.ullTotalPhys/(1024*1024);
#else
        mb=qint64(sysconf(_SC_PHYS_PAGES))*sysconf(_SC_PAGESIZE)/(1024*1024);
#endif
        return mb<1024?4096:int(qMin<qint64>(32768,mb));
    }
    Q_INVOKABLE QString browseForJava(){
        return QFileDialog::getOpenFileName(nullptr,tr("Choisis l’exécutable Java"),getSetting("JavaPath","").toString(),
#ifdef Q_OS_WIN
            "Java (javaw.exe java.exe);;Tous les fichiers (*)"
#else
            "Java (java);;Tous les fichiers (*)"
#endif
        );
    }
    Q_INVOKABLE QString javaPathFor(int v){return call({"java",v}).toString();}
    Q_INVOKABLE bool javaIsInstalled(int v){return !javaPathFor(v).isEmpty();}
    Q_INVOKABLE void installJava(int v){call({"install",v});}
    Q_INVOKABLE void createOfflineAccount(QString name,QString skin,QString variant){
        if(call({"add",name,skin,variant}).toBool()){
            reloadAccounts();emit notification("ok",tr("Compte « %1 » créé.").arg(name));
        }
    }
    Q_INVOKABLE void setDefaultAccount(QString id){if(call({"select",id}).toBool())reloadAccounts();}
    Q_INVOKABLE void removeAccount(QString id){if(call({"remove",id}).toBool())reloadAccounts();}
    Q_INVOKABLE void renameOfflineAccount(QString id,QString name){if(call({"rename",id,name}).toBool())reloadAccounts();}
    Q_INVOKABLE void setAccountSkin(QString id,QString skin,QString variant){if(call({"skin",id,skin,variant}).toBool())reloadAccounts();}
    Q_INVOKABLE void clearAccountSkin(QString id){setAccountSkin(id,"","classic");}
    Q_INVOKABLE void startMicrosoftLogin(){if(call({"login"}).toBool())emit microsoftLoginRunningChanged(true);}
    Q_INVOKABLE void cancelMicrosoftLogin(){call({"cancel","login"});}
    Q_INVOKABLE void refreshAccount(QString id){if(account(id)["kind"]=="Microsoft")startMicrosoftLogin();else reloadAccounts();}
    Q_INVOKABLE void openUrl(QString url){if(QUrl(url).scheme()=="https")QDesktopServices::openUrl(QUrl(url));}
    Q_INVOKABLE void copyToClipboard(QString text){QApplication::clipboard()->setText(text);}
    Q_INVOKABLE QString msaQrImageSource(QString url){return "image://msaqr/"+QString::fromLatin1(url.toUtf8().toHex());}
    Q_INVOKABLE void showOfflineNameDialog(){
        bool ok=false;
        auto name=QInputDialog::getText(nullptr,tr("Profil hors ligne"),tr("Pseudo"),QLineEdit::Normal,player(),&ok);
        if(ok && name!=player())createOfflineAccount(name,"Steve","classic");
    }
    Q_INVOKABLE QString importSkin(){
        const auto files=QFileDialog::getOpenFileNames(nullptr,tr("Importer un skin"),{},"PNG (*.png *.PNG)");
        if(files.isEmpty())return {};
        if(!QDir().mkpath(skinsDirectory())){
            emit notification("error",tr("Dossier des skins inaccessible."));
            return {};
        }
        QString imported;
        for(const auto &src:files){
            auto base=QFileInfo(src).completeBaseName().replace(QRegularExpression("[^a-zA-Z0-9_-]"),"_").left(130);
            QImageReader reader(src,"png");
            auto size=reader.size();
            if(base.isEmpty()||QFileInfo(src).size()>1048576||
               (size!=QSize(64,32)&&size!=QSize(64,64))||reader.read().isNull()){
                emit notification("error",tr("Skin PNG invalide : %1").arg(QFileInfo(src).fileName()));
                continue;
            }
            QString name=base;
            for(int n=2;bundled().contains(name)||QFileInfo::exists(skinFile(name,false));++n)
                name=base+"_"+QString::number(n);
            if(QFile::copy(src,skinFile(name,false)))imported=name;
            else emit notification("error",tr("Impossible de copier le skin %1.").arg(name));
        }
        if(!imported.isEmpty())reloadSkins();
        return imported;
    }
    Q_INVOKABLE bool deleteSkin(QString key){
        for(auto v:accounts){auto a=v.toMap();if(a["kind"]=="Microsoft" && a["skinKey"]==key){emit notification("error",tr("Retire d’abord ce skin du profil Microsoft."));return false;}}
        if(bundled().contains(key)||!QFile::remove(skinFile(key,false)))return false;
        for(auto v:accounts){auto a=v.toMap();if(a["kind"]=="Offline" && a["skinKey"]==key)call({"skin",a["internalId"],"","classic"});}
        reloadSkins();reloadAccounts();return true;
    }
    Q_INVOKABLE void openSkinsFolder(){showFolder(skinsDirectory());}
    void showFolder(const QString &path){
        if(path.isEmpty() || !QDir().mkpath(path)||!QDesktopServices::openUrl(QUrl::fromLocalFile(path)))
            emit notification("error",tr("Dossier inaccessible : %1").arg(path));
    }
    Q_INVOKABLE void openFolder(QString kind){
        if(kind=="launcher"){showFolder(root.absolutePath());return;}
        auto inst=instance(kind.section(':',1));if(inst.isEmpty())return;
        auto what=kind.section(':',0,0);
        auto dir=inst[what=="instance"?"dir":"gameDir"].toString();
        if(what=="mods")dir+="/mods";
        if(what=="worlds")dir+="/saves";
        if(what=="screenshots")dir+="/screenshots";
        showFolder(dir);
    }
    Q_INVOKABLE void viewWorlds(QString id){editInstance(id,"worlds");}
    Q_INVOKABLE void manageScreenshots(QString id){editInstance(id,"screenshots");}
    void showText(const QString &title, const QStringList &paths){
        QString text;
        for(const auto &path:paths){
            QFile f(path);
            if(f.open(QFile::ReadOnly))text+=QString::fromUtf8(f.readAll())+"\n\n";
        }
        auto w=new QPlainTextEdit(text);
        w->setAttribute(Qt::WA_DeleteOnClose);w->setWindowTitle("BerserkMC · "+title);
        w->setReadOnly(true);w->resize(760,560);w->show();
    }
    Q_INVOKABLE void openChangelog(){showText(tr("Nouveautés"),{":/changelog.md"});}
    Q_INVOKABLE void openLicenses(){
        QDir dir(":/legal");
        QStringList paths{dir.filePath("COPYING.md")};
        for(const auto &name:dir.entryList({"*.txt"},QDir::Files))paths<<dir.filePath(name);
        showText(tr("Licences"),paths);
    }
    bool updating=false;
    Q_INVOKABLE void checkForUpdates(){updateLauncher(true);}
    void updateLauncher(bool manual) {
        if(updating) return;
        updating=true;
        auto p=new QProcess(this);
        connect(p,&QProcess::errorOccurred,this,[this,p,manual](QProcess::ProcessError e){
            if(e!=QProcess::FailedToStart) return;
            updating=false;
            p->deleteLater();
            if(manual) emit notification("error",tr("Impossible de vérifier les mises à jour."));
        });
        connect(p,qOverload<int,QProcess::ExitStatus>(&QProcess::finished),this,
          [this,p,manual](int code,QProcess::ExitStatus status){
            updating=false;
            p->deleteLater();
            if(code || status!=QProcess::NormalExit){
                if(manual) emit notification("error",tr("Impossible de vérifier ou télécharger la mise à jour."));
                return;
            }
            const auto next=QString::fromUtf8(p->readAllStandardOutput()).trimmed();
            if(!next.isEmpty()) emit notification("info",tr("BerserkMC %1 sera installé au prochain démarrage.").arg(next));
            else if(manual) emit notification("info",tr("BerserkMC est à jour."));
        });
        p->start(QCoreApplication::applicationFilePath(),QStringList{"--update"});
    }
    Q_INVOKABLE bool minecraftVersionsLoading(){return loading;}
    Q_INVOKABLE QVariantList minecraftVersions(){
        if(!requested){requested=true;loading=call({"catalogue",false}).toBool();}
        return versions;
    }
    Q_INVOKABLE void retryMinecraftVersions(){if(!loading)loading=call({"catalogue",true}).toBool();}
    Q_INVOKABLE QVariantMap loaderVersionFilter(QString loader){
        if(!filters.contains(loader)){
            filters[loader]=QVariantMap{{"ok",true},{"all",true},{"versions",QStringList{}}};
            if(loader=="Forge"||loader=="NeoForge")call({"filter",loader});
        }
        return filters[loader].toMap();
    }
    Q_INVOKABLE bool createVanillaInstance(QString name,QString version,QString loader){
        if(!call({"create",name,version,loader}).toBool())return false;
        reloadInstances();emit notification("ok",tr("Instance « %1 » créée.").arg(name));return true;
    }
    Q_INVOKABLE void launchInstance(QString id){
        if(getSetting("ShowOfflineNameDialog",false).toBool() && kind()=="Offline"){
            bool ok=false;
            auto n=QInputDialog::getText(nullptr,tr("Profil hors ligne"),tr("Pseudo"),QLineEdit::Normal,player(),&ok);
            if(!ok)return;
            if(n!=player()){if(!call({"rename",activeId(),n}).toBool())return;reloadAccounts();}
        }
        if(!call({"launch",id}).toBool())return;
        running.append(id);emit runningInstancesChanged();
        emit notification("info",tr("Préparation de %1…").arg(instance(id)["name"].toString()));
        if(getSetting("ShowConsole",false).toBool())showConsole(id);
    }
    Q_INVOKABLE void killInstance(QString id){call({"cancel","game:"+id});}
    Q_INVOKABLE void duplicateInstance(QString id){
        if(installingProject()||!call({"duplicate",id,tr("copie")}).toBool())return;
        installing="duplicate";
        progress={{"title",tr("Duplication")},{"step",tr("Préparation…")},{"fraction",0.0},{"started",QDateTime::currentMSecsSinceEpoch()}};
        emit installationChanged();
    }
    Q_INVOKABLE void deleteInstance(QString id){
        if(QMessageBox::question(nullptr,tr("Retirer l’instance"),tr("Déplacer « %1 » dans le dossier archives ?").arg(instance(id)["name"].toString()))==QMessageBox::Yes)
            if(call({"archive",id}).toBool())reloadInstances();
    }
    Q_INVOKABLE void exportInstance(QString id){
        auto file=QFileDialog::getSaveFileName(nullptr,tr("Exporter l’instance"),id+".zip","ZIP (*.zip)");
        if(!file.isEmpty())call({"export",id,file});
    }
    Q_INVOKABLE QString pickImportFile(){return QFileDialog::getOpenFileName(nullptr,tr("Importer une instance"),{},"MultiMC (*.zip)");}
    Q_PROPERTY(QVariantMap installation READ installation NOTIFY installationChanged)
    QVariantMap installation() const {
        auto info=progress;
        info["queued"]=qMax(0,int(installs.size())-(installing=="duplicate"?0:1));
        return info;
    }
    Q_PROPERTY(bool installingProject READ installingProject NOTIFY installationChanged)
    bool installingProject() const {return !installing.isEmpty();}
    Q_INVOKABLE QString searchProjects(QVariantMap query){
        if(projectRequest)call({"cancel","projects:"+QString::number(projectRequest)});
        auto tag="projects:"+QString::number(++projectRequest);
        return call({"projects",tag,query}).toBool()?tag:QString();
    }
    Q_INVOKABLE void installProject(QVariantMap query,QString id){
        query["target"]=id;
        if(installs.contains(query)){emit notification("info",tr("Installation déjà prévue."));return;}
        installs.append(query);
        if(installing.isEmpty())startNext();
        else emit installationChanged();
    }
    Q_INVOKABLE void cancelProject(){if(!installing.isEmpty())call({"cancel",installing});}
    Q_INVOKABLE bool importInstance(QString path){return call({"import",path}).toBool();}
    Q_INVOKABLE void editInstance(QString id,QString page){
        reloadInstances();
        auto item=instance(id);
        if(!item.isEmpty())emit editorRequested(item,page);
    }
    QCache<QString,QVariantMap> modPreviews{80 * 1024 * 1024};
    Q_INVOKABLE void clearModPreviews(){modPreviews.clear();}
    Q_INVOKABLE QVariantMap editorPreview(QString id,QString page,QString name,QString cacheKey);
    Q_INVOKABLE QVariantList editorRows(QString id,QString page);
    Q_INVOKABLE QString editorText(QString id,bool notes);
    Q_INVOKABLE bool editorAction(QString id,QString op,QString arg,QString value);
    Q_INVOKABLE void editorFiles(QString id,QString page,QString action,QString name);
    Q_INVOKABLE void editNotes(QString id){editInstance(id,"notes");}
    Q_INVOKABLE void viewMods(QString id){editInstance(id,"mods");}
    void showConsole(QString id);
signals:
    void languageChanged();
    void accountsChanged();
    void skinsChanged();
    void instancesChanged();
    void projectsReady(QString tag,QVariantMap result,QString error);
    void installationChanged();
    void projectInstalled(QString instanceId,bool pack);
    void versionListChanged();
    void editorRequested(QVariantMap item,QString page);
    void choicesReady(QString tag,QStringList choices,QString error);
    void runningInstancesChanged();
    void notification(QString kind,QString message);
    void microsoftLoginRunningChanged(bool running);
    void microsoftLoginVerification(QString url,QString code,int expiresIn);
    void microsoftLoginStatus(QString status);
    void microsoftLoginProgress(qint64 current,qint64 total);
    void microsoftLoginFailed(QString reason);
    void microsoftLoginSucceeded(QString name);
};


void Bridge::showConsole(QString id) {
    if(consoles.value(id)){consoles[id]->show();return;}
    auto dialog=new QDialog;
    consoles[id]=dialog;
    dialog->setAttribute(Qt::WA_DeleteOnClose);
    dialog->setWindowTitle("BerserkMC · "+instance(id)["name"].toString());
    auto layout=new QVBoxLayout(dialog);
    auto text=new QPlainTextEdit;
    text->setReadOnly(true);
    layout->addWidget(text);
    auto timer=new QTimer(dialog);
    auto path=instance(id)["dir"].toString()+"/berserk.log";
    connect(timer,&QTimer::timeout,dialog,[path,text](){
        QFile log(path);
        if(!log.open(QFile::ReadOnly))return;
        if(log.size()>65536)log.seek(log.size()-65536);
        auto s=QString::fromUtf8(log.readAll());
        if(s!=text->toPlainText()){text->setPlainText(s);text->moveCursor(QTextCursor::End);}
    });
    timer->start(700);
    dialog->resize(760,470);
    dialog->show();
}

#include "editor.h"

class Images : public QQuickImageProvider {
    const Bridge &bridge;
    const QString provider;
public:
    Images(const Bridge &b,QString kind):QQuickImageProvider(Image),bridge(b),provider(kind){}
    QImage requestImage(const QString &id,QSize *size,const QSize &requested)override{
        const auto target=requested.isEmpty()?QSize(128,128):requested;
        QImage image;
        if(provider=="mmcicon"){
            image=QImage(target,QImage::Format_ARGB32_Premultiplied);
            image.fill(Qt::transparent);
            QPainter p(&image);
            QIcon(bridge.icon(id)).paint(&p,QRect(QPoint(),target));
        }else if(provider=="msaqr"){
            image=qrcode::generateQr(QString::fromUtf8(QByteArray::fromHex(id.toLatin1())),320,4);
            if(!requested.isEmpty())image=image.scaled(target,Qt::KeepAspectRatio,Qt::SmoothTransformation);
        }else{
            int dim=requested.isEmpty()?72:qMax(8,qMax(target.width(),target.height()));
            auto parts=id.section('?',0,0).split('/');
            auto kind=parts.value(0);
            auto key=QUrl::fromPercentEncoding(parts.value(1).toUtf8());
            bool slim=parts.value(2)=="slim";
            if(kind=="account"){
                auto account=bridge.account(key);
                key=account["skinKey"].toString();
                slim=account["skinVariant"]=="slim";
            }
            if(kind=="list" && parts.size()==2)slim=bundled().contains(key);
            auto path=bridge.skinFile(key,slim);
            QImage source;
            if(!path.isEmpty())source.load(path);
            image=QImage(dim,dim,QImage::Format_ARGB32_Premultiplied);
            image.fill(Qt::transparent);
            if(!source.isNull() && kind=="list"){
                Skins::SkinData skin({},source,key);
                image=skin.getListTexture(slim?Skins::Model::Slim:Skins::Model::Classic).scaled(dim,dim,Qt::IgnoreAspectRatio,Qt::FastTransformation);
            }else if(!source.isNull()){
                QPainter p(&image);
                p.fillRect(image.rect(),Qt::black);
                for(auto face:{Skins::head.front,Skins::head_cover.front})
                    p.drawImage(image.rect(),source.copy(int(face.x),int(face.y),int(face.w),int(face.h)));
            }
        }
        if(size)*size=image.size();
        return image;
    }
};

#ifdef BERSERK_TESTS
static QQuickItem *view(QQuickItem *item, const QString &name){
    if(item->property("viewTitle").toString()==name)return item;
    for(auto child:item->childItems())if(auto found=view(child,name))return found;
    return nullptr;
}
#endif

extern "C" int qt_run(void *state,const char *dir,const unsigned char *qml,const unsigned char *images) {
    QApplication::setAttribute(Qt::AA_EnableHighDpiScaling);
    QGuiApplication::setAttribute(Qt::AA_UseHighDpiPixmaps);
    int argc=1;char name[]="BerserkMC";char *argv[]={name,nullptr};
    QApplication app(argc,argv);
    app.setApplicationName("BerserkMC");
    app.setOrganizationName("BerserkMC");
    QLocale::setDefault(QLocale(QLocale::French,QLocale::France));
    if(!QResource::registerResource(qml)||!QResource::registerResource(images))return 2;
    app.setWindowIcon(QIcon(":/logo.png"));
    for(QString font:{"Geist-Regular.ttf","Geist-SemiBold.ttf","Geist-Bold.ttf","GeistMono-Regular.ttf","Caveat-Bold.ttf"})
        if(QFontDatabase::addApplicationFont(":/qml/fonts/"+font)<0)return 3;
    app.setFont(QFont("Geist"));
    QQuickStyle::setStyle("Basic");
    QUrl base("qrc:/qml/");
#ifdef BERSERK_TESTS
    const auto dev=qEnvironmentVariable("BERSERK_DEV_QML");
    if(!dev.isEmpty())base=QUrl::fromLocalFile(dev+"/");
#endif
    qmlRegisterSingletonType(base.resolved(QUrl("Theme.qml")),"BerserkMC.Ui",1,0,"Theme");
    Bridge bridge(state,QString::fromUtf8(dir));
    bridge.initLanguage();
#ifdef BERSERK_TESTS
    if(qEnvironmentVariableIsSet("BERSERK_CHECK_LANGUAGE")){
        Translation test;
        test.index=1;
        if(test.message("Java 25 installé.")!="Java 25 installed."||
           test.message("Cette opération est déjà en cours.")!="Operation already running."||
           test.message("Copie des fichiers")!="Copying files")return 8;
        for(const auto &key:test.entries.keys()){
            const auto row=test.entries[key].toArray();
            if(row.size()!=3)return 9;
            for(const auto &v:row){
                if(v.toString().isEmpty())return 10;
                for(auto token:{"%1","%2","%3"})
                    if(key.count(token)!=v.toString().count(token))return 11;
            }
        }
        return 0;
    }
#endif
    QQmlApplicationEngine engine;
    QObject::connect(&bridge,&Bridge::languageChanged,&engine,&QQmlEngine::retranslate);
    for(QString provider:{"mmcicon","skins","msaqr"})
        engine.addImageProvider(provider,new Images(bridge,provider));
    engine.rootContext()->setContextProperty("App",&bridge);
    const auto mainUrl=base.resolved(QUrl("Main.qml"));
    engine.load(mainUrl);
    if(engine.rootObjects().isEmpty())return 4;
#ifdef BERSERK_TESTS
    QTimer poll;
    if(!dev.isEmpty()){
        auto timestamps=[&dev]{
            QMap<QString,QDateTime> files;
            QDirIterator it(dev,{"*.qml"},QDir::Files,QDirIterator::Subdirectories);
            while(it.hasNext()){
                it.next();
                files.insert(it.filePath(),it.fileInfo().lastModified());
            }
            return files;
        };
        QObject::connect(&poll,&QTimer::timeout,&app,[&,timestamps,last=timestamps()]() mutable {
            auto now=timestamps();
            if(last==now)return;
            last=now;
            auto old=qobject_cast<QQuickWindow*>(engine.rootObjects().first());
            const auto section=old->property("currentSection").toString();
            engine.clearComponentCache();
            engine.load(mainUrl);
            if(engine.rootObjects().size()<2)return;
            auto next=qobject_cast<QQuickWindow*>(engine.rootObjects().last());
            next->setGeometry(old->geometry());
            next->setVisibility(old->visibility());
            delete old;
            const QMap<QString,QByteArray> actions={{"SKINS","skinsRequested"},{"RÉGLAGES","settingsRequested"},{"COMPTES","accountsRequested"},{"NOUVELLE INSTANCE","newInstanceRequested"}};
            if(actions.contains(section))
                if(auto item=view(next->contentItem(),"BIBLIOTHÈQUE"))
                    QMetaObject::invokeMethod(item,actions.value(section).constData());
            QFile log(dev+"/../../target/dev.log");
            if(log.open(QFile::Append))log.write("QML reloaded\n");
        });
        poll.start(300);
    }
    auto capture=qEnvironmentVariable("BERSERK_PREVIEW");
    if(!capture.isEmpty()){
        auto window=qobject_cast<QQuickWindow*>(engine.rootObjects().first());
        auto action=qEnvironmentVariable("BERSERK_PAGE");
        QTimer::singleShot(350,window,[&,window,action]{
            if(action=="duplicateTest"){
                bridge.duplicateInstance("Fabric-Test");
                bridge.duplicateInstance("Fabric-Test");
            }else if(action.startsWith("language:")){
                bridge.changeLanguage(action.section(':',1));
                if(bridge.language()!=action.section(':',1))app.exit(7);
            }else if(action.startsWith("editor:")){
                auto parts=action.split(':');
                bridge.editInstance(parts.value(1),parts.value(2));
                if(parts.value(3)=="forge"){
                    auto w=window->findChild<QQuickWindow*>("instanceEditor");
                    if(w)QMetaObject::invokeMethod(w,"choose",Q_ARG(QVariant,QVariant("net.minecraftforge")));
                }
            }else if(action=="avatarTest"){
                bridge.createOfflineAccount("TestLocal","Steve","classic");
                QTimer::singleShot(600,window,[&,window]{
                    window->grabWindow().save(capture+".before.png");
                    bridge.setAccountSkin(bridge.activeId(),"Makena","classic");
                });
            }else if(action=="first"){
                bridge.createOfflineAccount("TestLocal","Steve","classic");
            }else if(!action.isEmpty()){
                auto item=view(window->contentItem(),"BIBLIOTHÈQUE");
                if(!item||!QMetaObject::invokeMethod(item,action.toLatin1().constData()))app.exit(5);
            }
        });
        QTimer::singleShot(1650,window,[&,window,capture]{
            auto editor=window->findChild<QQuickWindow*>("instanceEditor");
            auto target=editor&&editor->isVisible()?editor:window;
            app.exit(target->grabWindow().save(capture)?0:6);
        });
    }
#endif
    return app.exec();
}
extern "C" void qt_error(const char *text){
    int argc=1;char name[]="BerserkMC";char *argv[]={name,nullptr};
    QApplication app(argc,argv);
    QMessageBox::critical(nullptr,"BerserkMC",QString::fromUtf8(text));
}
#include "bridge.moc"
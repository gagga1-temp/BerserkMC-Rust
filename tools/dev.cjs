const {execFileSync} = require('node:child_process')
const {existsSync} = require('node:fs')
const {resolve} = require('node:path')
const env = process.env
if (existsSync('target/cargo')) env.CARGO_HOME = resolve('target/cargo')
if (process.platform === 'win32') {
  env.QT_HOME ||= resolve('target/qa/Qt/5.15.2/msvc2019_64')
  env.PATH = resolve(env.QT_HOME, 'bin') + ';' + env.PATH
  env.QMAKE = resolve(env.QT_HOME, 'bin/qmake.exe')
}
execFileSync('cargo', ['build', '--locked'], {stdio:'inherit'})
env.BERSERK_DEV_QML = resolve('qt/qml')
env.QML_DISABLE_DISK_CACHE = '1'
execFileSync(resolve('target/debug/berserkmc' + (process.platform === 'win32' ? '.exe' : '')), ['--dir', resolve('target/qa/profile')], {stdio:'inherit'})

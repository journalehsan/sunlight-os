// Isolated DevVM registry. Run in a private directory with server.key,
// server.pem (SAN 10.0.2.2), index.key (Ed25519) and a v1 index template.
// Arguments are the template, old tar, new tar and exact new version.
import { readFileSync as read, writeFileSync as write, existsSync } from 'node:fs'
import { createHash, createPublicKey, sign, randomUUID } from 'node:crypto'
import { createServer } from 'node:https'

const [template, first, second, version] = process.argv.slice(2)
const hash = data => createHash('sha256').update(data).digest('hex')
const key = read('index.key')
const pin = createPublicKey(key).export({format:'der',type:'spki'}).subarray(-32)
const {signed} = JSON.parse(read(template)).data
const old = signed.releases[0]
const a = read(first), b = read(second)
if (hash(a) !== old.sha256 || hash(b) === old.sha256 || !version || version === old.version)
    throw Error('Require the template artifact and a distinct new release')
const next = {...old, version, byte_size:b.length, sha256:hash(b),
    artifact_url:'/api/v1/artifacts/'+randomUUID()+'/'+hash(b)}
const now = Math.floor(Date.now()/1000)
Object.assign(signed, {key_id:hash(pin), sequence:1, issued_at:now-60,
    expires_at:now+86340, releases:[old,next]})
// A restart continues serving exactly the same accepted release URLs.
if (existsSync('accepted.json')) {
    const saved = JSON.parse(read('accepted.json')).data.signed
    if (saved.key_id !== signed.key_id || saved.releases[0].sha256 !== old.sha256 ||
        saved.releases[1].sha256 !== next.sha256 || saved.releases[1].version !== version)
        throw Error('Use a new private directory for a different release or signing key')
    Object.assign(next, saved.releases[1])
    Object.assign(signed, saved)
}
const keys = [...new Set([...Object.keys(signed),...Object.keys(old)])].sort()
function envelope(index=signed) {
    const signature = sign(null,Buffer.from(JSON.stringify(index,keys)),key).toString('hex')
    return JSON.stringify({data:{signed:index,algorithm:'Ed25519',signature}})
}
if (!existsSync('accepted.json')) write('accepted.json',envelope())
write('repository.json',JSON.stringify({origin:'https://10.0.2.2:18443',
    public_key:pin.toString('hex'),channel:old.channel}))
const server = createServer({cert:read('server.pem'),key:read('server.key')},(req,res)=>{
    const mode = existsSync('fault') ? read('fault','utf8').trim() : ''
    console.log(new Date().toISOString(),mode,req.url)
    if (req.url === '/api/v1/repository/index') {
        const index = structuredClone(signed)
        if (mode === 'incompatible') {
            index.sequence = 2
            index.releases[1].abi = 'HLNX02'
        } else if (mode === 'restore') {
            index.sequence = 3
        }
        const json = envelope(index)
        res.setHeader('Content-Type','application/json')
        res.end(mode==='signature' ? json.replace('"sequence":1','"sequence":2') : json)
        return
    }
    const bytes = req.url===old.artifact_url ? a : req.url===next.artifact_url ? b : null
    if (!bytes) {res.writeHead(404).end();return}
    res.writeHead(200,{'Content-Type':'application/x-tar','Content-Length':bytes.length})
    if (mode==='truncate') {res.write(bytes.subarray(0,4096),()=>res.destroy());return}
    if (mode==='digest') {res.write(Buffer.from([bytes[0]^1]));res.end(bytes.subarray(1));return}
    res.end(bytes)
})
server.listen(18443,'127.0.0.1')

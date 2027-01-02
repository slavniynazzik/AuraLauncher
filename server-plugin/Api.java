package ru.aura;

import com.google.gson.*;
import com.sun.net.httpserver.*;
import java.net.*;
import java.nio.file.*;
import java.security.*;
import java.util.*;
import java.util.concurrent.*;
import javax.crypto.SecretKeyFactory;
import javax.crypto.spec.PBEKeySpec;
import javax.net.ssl.*;
import static java.nio.charset.StandardCharsets.UTF_8;

final class Api {
    static final Gson JSON = new Gson();
    static final SecureRandom RNG = new SecureRandom();
    final Path dir;
    ClientFolder clientFolder;
    final Map<String, Invite> invites = new HashMap<>();
    final Map<String, Session> sessions = new ConcurrentHashMap<>();
    record Ticket(String access,String name,String uuid,InetAddress address,long expires) {}
    final Map<String,Ticket> tickets=new ConcurrentHashMap<>();
    String ticket(String token,InetAddress address) throws Exception {
        checkVersion(session(token));
        long now=System.currentTimeMillis();
        Session session=session(token);
        if(session==null || session.accessUntil<=now) throw new SecurityException();
        Account account=read(session.name);
        if(!account.uuid.equals(allowed.get(session.name))) throw new SecurityException();
        tickets.values().removeIf(t->t.expires<=now || t.name.equals(session.name));
        byte[] bytes=new byte[24];
        RNG.nextBytes(bytes);
        String key=HexFormat.of().formatHex(bytes);
        tickets.put(key,new Ticket(token,session.name,account.uuid,address,now+30000));
        return key;
    }
    java.util.function.Consumer<String> diagnostic=ignored->{};
    Session reject(String reason) {
        diagnostic.accept("PAL manual login: "+reason);
        return null;
    }
    boolean consume(String host,String name,String uuid,InetAddress address) {
        return claim(host,name,uuid,address)!=null;
    }
    Session claim(String host,String name,String uuid,InetAddress address) {
        if(!host.matches("[0-9a-f]{48}\\.aura\\.invalid")) return null;
        var t=tickets.remove(host.substring(0,48));
        if(t==null) return reject("unknown or reused ticket");
        if(t.expires<=System.currentTimeMillis()) return reject("expired ticket");
        if(!t.address.equals(address)) return reject("HTTPS and game IP differ");
        if(!t.name.equals(name) || !t.uuid.equals(uuid) || !uuid.equals(allowed.get(name)))
            return reject("name, UUID or whitelist mismatch");
        var s=session(t.access);
        if(s==null || !s.name.equals(name) || s.accessUntil<=System.currentTimeMillis())
            return reject("session ended");
        return s;
    }
    final Map<String, Integer> attempts = new HashMap<>();
    long window;
    volatile Map<String,String> allowed = Map.of();
    volatile Object server, stats, whitelist;
    interface WhitelistChange { Object apply(String token,String name,boolean add) throws Exception; }
    WhitelistChange changeWhitelist;
    record PlayerRequest(String action,String name,String uuid,int minutes) {
        Date expiration(long now) {return minutes==0?null:new Date(now+minutes*60000L);}
        void checkTarget(boolean operator,boolean banned,boolean linked) {
            if(action.equals("reset") && banned) throw new Conflict("Нельзя сбросить пароль заблокированного игрока");
            if(action.equals("ban") && (operator || banned))
                throw new Conflict(operator?"Оператора нельзя забанить из лаунчера":"Игрок уже забанен");
            if(action.equals("unban") && !banned) throw new Conflict("У игрока нет активного бана");
            if(action.equals("grant") && (operator || banned || !linked))
                throw new Conflict("Нужен связанный аккаунт Aura без бана и прав оператора");
        }
    }
    interface PlayerAction { Object apply(String token,PlayerRequest request) throws Exception; }
    PlayerAction playerAction;
    PlayerRequest parsePlayer(JsonObject body) {
        String action=field(body,"action"),name=checkedName(field(body,"name")),uuid=field(body,"uuid");
        if(!uuid.equals(allowed.get(name))) throw new Conflict("Обновите белый список. Игрок изменился или удалён");
        int minutes=0;
        switch(action) {
            case "ban" -> {
                var value=body.get("minutes");
                if(value==null || !value.isJsonPrimitive() || !value.getAsJsonPrimitive().isNumber()
                    || !value.getAsString().matches("0|[1-9][0-9]{0,6}")) throw new IllegalArgumentException();
                minutes=value.getAsInt();
                if(minutes>5256000) throw new IllegalArgumentException();
            }
            case "grant","reset" -> {
                if(!name.equals(field(body,"confirmation"))) throw new Conflict("Подтвердите ник игрока");
            }
            case "stats","unban" -> {}
            default -> throw new IllegalArgumentException();
        }
        return new PlayerRequest(action,name,uuid,minutes);
    }
    boolean linked(PlayerRequest request) throws Exception {
        if(!Files.exists(path(request.name))) return false;
        Account a=read(request.name);
        return request.name.equals(a.name) && request.uuid.equals(a.uuid) && a.hash==null;
    }
    synchronized void revoke(String name) {
        if(sessions.values().removeIf(s->s.name.equals(name)))persist();
        tickets.values().removeIf(t->t.name.equals(name));
        recoveries.remove(name);
        invites.remove(name);
    }
    static final class Conflict extends RuntimeException {
        Conflict(String message){super(message);}
    }
    static String checkedName(String name) {
        if(!name.matches("[a-zA-Z0-9_]{3,16}")) throw new IllegalArgumentException();
        return name;
    }
    synchronized Object adminInvite(String name, String issuer) {
        String id=allowed.get(checkedName(name));
        if(id==null) throw new Conflict("Ник отсутствует в белом списке");
        if(id.equals(issuer)) throw new Conflict("Нельзя выдать код себе");
        if(Files.exists(path(name))) throw new Conflict("Аккаунт уже зарегистрирован");
        return Map.of("message",invite(name));
    }
    volatile Set<String> admins = Set.of();
    final ThreadPoolExecutor pool = new ThreadPoolExecutor(4,4,0,TimeUnit.SECONDS,
        new ArrayBlockingQueue<>(48), new ThreadPoolExecutor.AbortPolicy());
    HttpsServer http;
    record Recovery(String uuid,String issuer,String version,String code,long expires) {}
    final Map<String,Recovery> recoveries=new ConcurrentHashMap<>();
    synchronized String recovery(String token,PlayerRequest target,String version) throws Exception {
        requireAdmin(token);
        var issuer=read(session(token).name).uuid;
        var id=target.uuid;
        if(!"reset".equals(target.action) || version==null || !id.equals(allowed.get(target.name))
            || issuer.equals(id) || busy.contains(target.name)) throw new SecurityException();
        String code="R-"+random().substring(0,16);
        invites.remove(target.name);
        recoveries.put(target.name,new Recovery(id,issuer,version,code,System.currentTimeMillis()+900000));
        return code;
    }
    record Invite(String code, long expires) {}
    interface Identity {
        String version(UUID id,String name) throws Exception;
        String verify(UUID id,String name,String password,InetAddress ip,boolean create) throws Exception;
        void reset(UUID id,String name,String next,String expected,String otp) throws Exception;
        void change(UUID id,String name,String password,String next,InetAddress ip) throws Exception;
    }
    Identity identity;
    final Set<String> busy=ConcurrentHashMap.newKeySet();
    static final long WEEK=TimeUnit.DAYS.toMillis(7);
    static final long HOUR=TimeUnit.HOURS.toMillis(1);
    record Session(String name,String uuid,String refresh,long expires,long accessUntil,String version) {}
    static String fingerprint(String token){
        try{return digest("SHA-256",token.getBytes(UTF_8));}
        catch(Exception e){throw new IllegalStateException(e);}
    }
    Session session(String token){return sessions.get(fingerprint(token));}
    private Session refreshSession(JsonObject body){
        String key=fingerprint(field(body,"refreshToken"));
        return sessions.values().stream().filter(s->s.refresh.equals(key)&&s.expires>System.currentTimeMillis()).findFirst().orElse(null);
    }
    private synchronized void persist(){
        try{
            saveJson("sessions.json",JSON.toJsonTree(sessions));
        }catch(Exception e){throw new IllegalStateException("Cannot save launcher sessions",e);}
    }
    private void restore(){
        var file=dir.resolve("sessions.json");
        if(!Files.isRegularFile(file,LinkOption.NOFOLLOW_LINKS))return;
        try{
            long now=System.currentTimeMillis();
            var saved=JsonParser.parseString(Files.readString(file)).getAsJsonObject();
            for(var item:saved.entrySet()){
                Session s=JSON.fromJson(item.getValue(),Session.class);
                if(item.getKey().matches("[a-f0-9]{64}")&&s.expires>now&&s.expires<=now+WEEK
                    &&s.accessUntil<=s.expires&&s.accessUntil<=now+HOUR&&s.name.matches("[a-zA-Z0-9_]{3,16}")
                    &&s.refresh.matches("[a-f0-9]{64}")&&s.version.matches("[a-f0-9]{64}")&&s.uuid!=null)
                    sessions.put(item.getKey(),s);
            }
        }catch(Exception e){
            sessions.clear();
            System.err.println("[AuraBridge] Cannot restore launcher sessions, login required");
        }
    }

    void checkVersion(Session session) throws Exception {
        if(session==null) throw new SecurityException();
        String uuid=allowed.get(session.name);
        String current=uuid!=null&&uuid.equals(session.uuid)?identity.version(UUID.fromString(uuid),session.name):null;
        if(current==null || !session.version.equals(fingerprint(current))) {
            if(sessions.values().remove(session))persist();
            tickets.values().removeIf(t->session.name.equals(t.name));
            throw new SecurityException();
        }
    }
    record Account(String name,String uuid,String salt,String hash,String skinUrl,String skinModel) {}
    Api(Path dir) { this.dir=dir; restore(); }
    static String random() {
        byte[] bytes=new byte[24];
        RNG.nextBytes(bytes);
        return Base64.getUrlEncoder().withoutPadding().encodeToString(bytes);
    }
    static byte[] derive(String pass,String salt) throws Exception {
        var spec=new PBEKeySpec(pass.toCharArray(),salt.getBytes(UTF_8),600000,256);
        try { return SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).getEncoded(); }
        finally { spec.clearPassword(); }
    }
    void provision() throws Exception {
        Path pass=dir.resolve("tls.pass"), key=dir.resolve("tls.p12");
        if(Files.exists(pass) || Files.exists(key)) return;
        Files.writeString(pass,random(),StandardOpenOption.CREATE_NEW);
        String tool=Path.of(System.getProperty("java.home"),"bin",
            System.getProperty("os.name").startsWith("Windows")?"keytool.exe":"keytool").toString();
        Process p=new ProcessBuilder(tool,"-genkeypair","-alias","aura","-keyalg","RSA",
            "-keysize","3072","-dname","CN=1.msk.game.apexnodes.xyz","-ext",
            "SAN=dns:1.msk.game.apexnodes.xyz","-validity","730","-keystore",key.toString(),
            "-storepass:file",pass.toString()).redirectErrorStream(true)
            .redirectOutput(ProcessBuilder.Redirect.DISCARD).start();
        if(!p.waitFor(30,TimeUnit.SECONDS) || p.exitValue()!=0) {
            p.destroyForcibly();
            throw new java.io.IOException("keytool");
        }
    }
    void start(int port) throws Exception {
        Files.createDirectories(dir.resolve("accounts"));
        provision();
        char[] password=Files.readString(dir.resolve("tls.pass")).trim().toCharArray();
        KeyStore ks=KeyStore.getInstance("PKCS12");
        try(var in=Files.newInputStream(dir.resolve("tls.p12"))) { ks.load(in,password); }
        Files.write(dir.resolve("apex.der"),ks.getCertificate("aura").getEncoded());
        var km=KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
        km.init(ks,password);
        var context=SSLContext.getInstance("TLS");
        context.init(km.getKeyManagers(),null,RNG);
        http=HttpsServer.create(new InetSocketAddress(port),32);
        http.setHttpsConfigurator(new HttpsConfigurator(context));
        http.createContext("/v1/",this::handle);
        http.setExecutor(pool);
        http.start();
    }
    void stop() { if(http!=null) http.stop(0); pool.shutdownNow(); }
    Path path(String n) { return dir.resolve("accounts").resolve("user-"+n.toLowerCase(Locale.ROOT)+".json"); }
    synchronized String invite(String name) {
        if(!name.matches("[a-zA-Z0-9_]{3,16}") || !allowed.containsKey(name) || Files.exists(path(name)))
            return "Проверьте регистр ника, белый список и наличие аккаунта.";
        String code=random().substring(0,16);
        recoveries.remove(name);
        invites.put(name,new Invite(code,System.currentTimeMillis()+900000));
        return name+" — "+code+" (15 мин)";
    }
    Account read(String n) throws Exception { return JSON.fromJson(Files.readString(path(n)),Account.class); }
    void write(Account a) throws Exception {
        Path tmp=Files.createTempFile(dir.resolve("accounts"),"save-", ".tmp");
        try {
            Files.writeString(tmp,JSON.toJson(a));
            Files.move(tmp,path(a.name),StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
        } finally { Files.deleteIfExists(tmp); }
    }
    Object profile(Account a) {
        return Map.of("name",a.name,"uuid",a.uuid,"role",admins.contains(a.uuid)?"admin":"player",
            "skinModel",a.skinModel,"skinUrl",a.skinUrl);
    }
    synchronized Object issue(Account a,String version) {
        return rotate(a,fingerprint(version),System.currentTimeMillis()+WEEK);
    }
    private synchronized Object rotate(Account a,String credential,long expires) {
        long now=System.currentTimeMillis();
        if(!a.uuid.equals(allowed.get(a.name))||expires<=now)throw new SecurityException();
        String access=random(),refresh=random();
        long accessUntil=Math.min(expires,now+HOUR);
        var previous=new HashMap<>(sessions);
        sessions.values().removeIf(s->s.name.equals(a.name)||s.expires<=now);
        sessions.put(fingerprint(access),new Session(a.name,a.uuid,fingerprint(refresh),expires,accessUntil,credential));
        try{persist();}catch(RuntimeException e){sessions.clear();sessions.putAll(previous);throw e;}
        return Map.of("accessToken",access,"refreshToken",refresh,"expiresIn",Math.max(1,(accessUntil-now)/1000),"profile",profile(a));
    }
    static String field(JsonObject o,String key) {
        var v=o.get(key);
        return v!=null && v.isJsonPrimitive() && v.getAsJsonPrimitive().isString()?v.getAsString():"";
    }
    synchronized boolean limit(String address) {
        long now=System.currentTimeMillis();
        if(now-window>60000){window=now;attempts.clear();}
        return attempts.size()>4096 || attempts.merge(address,1,Integer::sum)>12;
    }
    Object auth(String route,JsonObject body,InetAddress ip) throws Exception {
        String n=field(body,"login"), pass=field(body,"password");
        String uuid=allowed.get(n);
        if(uuid==null || !n.matches("[a-zA-Z0-9_]{3,16}") || pass.isEmpty() || pass.length()>128 || !busy.add(n))
            throw new SecurityException();
        try {
            Account old=Files.exists(path(n))?read(n):null;
            boolean registration=route.equals("POST /v1/auth/register");
            Recovery reset=null;
            String[] proof=field(body,"invite").split("[.]",2);
            if(registration) {
                if(pass.chars().anyMatch(Character::isWhitespace) || pass.length()<6) throw new IllegalArgumentException();
                synchronized(this) {
                    Invite i=invites.get(n);
                    Recovery r=recoveries.get(n);
                    if(r!=null && r.code.equals(proof[0])) {
                        if(r.expires<=System.currentTimeMillis() || !uuid.equals(r.uuid) || uuid.equals(r.issuer)
                            || !admins.contains(r.issuer) || (old!=null && (!old.uuid.equals(uuid)||!old.name.equals(n))))
                            throw new SecurityException();
                        recoveries.remove(n);
                        reset=r;
                    } else if(old!=null || i==null || i.expires<System.currentTimeMillis() || !i.code.equals(field(body,"invite")))
                        throw new SecurityException();
                }
            } else if(old==null || !old.name.equals(n) || !old.uuid.equals(uuid)) throw new SecurityException();
            UUID id=UUID.fromString(uuid);
            boolean create=registration;
            if(!registration && old.hash!=null && !old.hash.isEmpty() && identity.version(id,n)==null) {
                if(!MessageDigest.isEqual(derive(pass,old.salt),Base64.getDecoder().decode(old.hash))) throw new SecurityException();
                create=true;
            }
            if(reset!=null) {
                identity.reset(id,n,pass,reset.version,proof.length==2?proof[1]:"");
                revoke(n);
            }
            String version=identity.verify(id,n,pass,ip,create && reset==null);
            if(version==null) throw new SecurityException();
            synchronized(this) {
                if(!uuid.equals(allowed.get(n))) throw new SecurityException();
                Account profile=old==null?new Account(n,uuid,null,null,"","classic"):read(n);
                if(registration || profile.hash!=null) {
                    profile=new Account(n,uuid,null,null,profile.skinUrl,profile.skinModel);
                    write(profile);
                }
                invites.remove(n);
                return issue(profile,version);
            }
        } finally {busy.remove(n);}
    }
    Object changePassword(String token,JsonObject body,InetAddress ip) throws Exception {
        Session s=session(token);
        if(s==null || s.accessUntil<=System.currentTimeMillis()) throw new SecurityException();
        String next=field(body,"newPassword"), old=field(body,"password");
        if(next.length()<6 || next.length()>128 || next.equals(old) || next.chars().anyMatch(Character::isWhitespace))
            throw new Conflict("Выберите другой пароль от 6 до 128 символов без пробелов");
        if(!busy.add(s.name)) throw new SecurityException();
        try {
            checkVersion(s);
            UUID id=UUID.fromString(read(s.name).uuid);
            identity.change(id,s.name,old,next,ip);
            revoke(s.name);
            return Map.of("changed",true);
        } finally {busy.remove(s.name);}
    }
    synchronized Object api(String route,String token,JsonObject body) throws Exception {
        long now=System.currentTimeMillis();
        if(sessions.values().removeIf(s->s.expires<=now))persist();
        switch(route) {
            case "GET /v1/server": return server;
            case "GET /v1/news": return data("news.json","[]");
            case "GET /v1/launcher/config": return Map.of("version","26.3","javaMajor",25,"memoryMb",4096);
            case "POST /v1/auth/refresh":
                Session saved=refreshSession(body);
                if(saved==null||!saved.uuid.equals(allowed.get(saved.name)))throw new SecurityException();
                Account account=read(saved.name);
                if(!saved.uuid.equals(account.uuid))throw new SecurityException();
                return rotate(account,saved.version,saved.expires);
            case "POST /v1/auth/logout":
                if(sessions.remove(fingerprint(token))!=null)persist();
                return Map.of();
        }
        Session s=session(token);
        if(s==null || s.accessUntil<=now) throw new SecurityException();
        Account a=read(s.name);
        if(!a.uuid.equals(allowed.get(a.name))) throw new SecurityException();
        switch(route) {

            case "POST /v1/library": {
                String name="library-"+UUID.fromString(a.uuid)+".json";
                var prefs=((JsonElement)data(name,"{\"favorites\":[]}")).getAsJsonObject();
                var ids=prefs.getAsJsonArray("favorites");
                String id=field(body,"favorite"),seen=field(body,"seen");
                if(!id.isEmpty()){
                    if(!id.matches("[A-Za-z0-9]{1,64}"))throw new IllegalArgumentException();
                    ids.remove(new JsonPrimitive(id));
                    if(body.get("enabled").getAsBoolean())ids.add(id);
                    if(ids.size()>100)throw new Conflict("Не больше 100 избранных проектов");
                }
                if(seen.matches("[a-f0-9]{12}"))prefs.addProperty("seen",seen);
                if(!id.isEmpty()||!seen.isEmpty())saveJson(name,prefs);
                if(clientFolder!=null)prefs.add("catalog",clientFolder.manifest(true));
                return prefs;
            }
            case "GET /v1/client/manifest": return clientFolder!=null ? clientFolder.manifest("1".equals(field(body,"catalog"))) : data("manifest.json","{\"version\":\"26.3\",\"files\":[]}");
            case "PATCH /v1/profile":
                String skin=body.has("skinUrl")?field(body,"skinUrl"):a.skinUrl;
                String model=body.has("skinModel")?field(body,"skinModel"):a.skinModel;
                if(skin.length()>2048 || !(skin.isEmpty() || skin.startsWith("https://")) ||
                    !Set.of("classic","slim").contains(model)) throw new IllegalArgumentException();
                var next=new Account(a.name,a.uuid,a.salt,a.hash,skin,model);
                write(next); return profile(next);
        }
        if(!admins.contains(a.uuid)) throw new SecurityException();
        return switch(route) {
            case "POST /v1/admin/news" -> publish(body);
            case "POST /v1/admin/invite" -> adminInvite(field(body,"name"),a.uuid);
            case "POST /v1/admin/client-files" -> changeFile(body,false);
            case "DELETE /v1/admin/client-files" -> changeFile(body,true);
            case "GET /v1/admin/server-stats" -> stats;
            case "GET /v1/admin/whitelist" -> whitelist;
            case "GET /v1/admin/client-files" -> clientFolder!=null ? clientFolder.manifest(false) : data("manifest.json","{\"version\":\"26.3\",\"files\":[]}");
            default -> throw new UnsupportedOperationException();
        };
    }
    synchronized void requireAdmin(String token) throws Exception {
        var s=session(token);
        if(s==null || s.accessUntil<=System.currentTimeMillis()) throw new SecurityException();
        Account a=read(s.name);
        if(!a.uuid.equals(allowed.get(s.name)) || !admins.contains(a.uuid)) throw new SecurityException();
    }
    void saveJson(String name,JsonElement value) throws Exception {
        Path tmp=Files.createTempFile(dir,"save-", ".tmp");
        try {
            Files.writeString(tmp,JSON.toJson(value));
            Files.move(tmp,dir.resolve(name),StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
        } finally { Files.deleteIfExists(tmp); }
    }
    Object publish(JsonObject b) throws Exception {
        String id=field(b,"id"), action=field(b,"action");
        var saved=((JsonElement)data("news.json","[]")).getAsJsonArray();
        int index=-1;
        if(!id.isEmpty()) {
            for(int i=0;i<saved.size();i++) if(id.equals(field(saved.get(i).getAsJsonObject(),"id"))) {index=i;break;}
            if(index<0) throw new Conflict("Публикация уже удалена. Обновите новости.");
        }
        if(action.equals("delete")) {
            if(index<0) throw new IllegalArgumentException();
            saved.remove(index);
            saveJson("news.json",saved);
            return saved;
        }
        if(!action.isEmpty()) throw new IllegalArgumentException();
        String title=field(b,"title").strip(), tag=field(b,"tag"), body=field(b,"body").strip();
        String excerpt=field(b,"excerpt").strip();
        String icon=switch(tag) {
            case "Ивенты" -> "sword";
            case "Сезон" -> "leaf";
            case "Обновления" -> "spark";
            case "Правила" -> "crown";
            case "Объявления" -> "star";
            default -> throw new IllegalArgumentException();
        };
        if(title.isEmpty() || title.length()>120 || body.isEmpty() || body.length()>16000 || excerpt.length()>240)
            throw new IllegalArgumentException();
        if(excerpt.isEmpty()) {
            String plain=body.replaceAll("[#>*_`~]","").replaceAll("\\s+"," ").strip();
            excerpt=plain.isEmpty()?title:plain.substring(0,plain.offsetByCodePoints(0,Math.min(160,plain.codePointCount(0,plain.length()))));
        }
        var items=new JsonArray();
        var article=JSON.toJsonTree(Map.of("id",index<0?UUID.randomUUID().toString():id,"title",title,"tag",tag,
            "body",body,"excerpt",excerpt,"date",index<0?java.time.Instant.now().toString():field(saved.get(index).getAsJsonObject(),"date"),
            "accent",List.of("#ab4960","#532747"),"icon",icon));
        if(index<0) items.add(article);
        else saved.set(index,article);
        items.addAll(saved);
        saveJson("news.json",items);
        return items;
    }
    static final int MAX_FILE=32*1024*1024;
    static final String FILE_BASE="https://1.msk.game.apexnodes.xyz:24388/v1/files/";
    static String digest(String algorithm,byte[] content) throws Exception {
        return HexFormat.of().formatHex(MessageDigest.getInstance(algorithm).digest(content));
    }
    Object changeFile(JsonObject input,boolean delete) throws Exception {
        String path=field(input,"path");
        if(path.length()>200 || !path.matches("(mods/|resourcepacks/)[a-zA-Z0-9_+() .-]+\\.(?i:jar|zip)"))
            throw new IllegalArgumentException();
        String name=path.substring(path.indexOf('/')+1).toLowerCase(Locale.ROOT);
        if(name.startsWith(".") || name.endsWith(".jar")!=path.startsWith("mods/") ||
           name.matches("(con|prn|aux|nul|com[1-9]|lpt[1-9])\\..*") || name.substring(0,name.length()-4).matches(".*[ .]"))
            throw new IllegalArgumentException();
        if(clientFolder!=null) return clientFolder.change(path,delete?null:Base64.getDecoder().decode(field(input,"contentBase64")));
        var manifest=((JsonElement)data("manifest.json","{\"version\":\"26.3\",\"files\":[]}")).getAsJsonObject();
        var files=manifest.getAsJsonArray("files");
        for(int i=files.size()-1;i>=0;i--) {
            String old=field(files.get(i).getAsJsonObject(),"path");
            if(old.equalsIgnoreCase(path)) {
                if(!old.equals(path)) throw new IllegalArgumentException();
                files.remove(i);
            }
        }
        if(!delete) {
            byte[] content=Base64.getDecoder().decode(field(input,"contentBase64"));
            if(content.length<4 || content.length>MAX_FILE || content[0]!='P' || content[1]!='K')
                throw new IllegalArgumentException();
            Path folder=Files.createDirectories(dir.resolve("files"));
            String hash=digest("SHA-256",content);
            Path tmp=Files.createTempFile(folder,"upload-", ".tmp");
            try {
                Files.write(tmp,content);
                try(var archive=new java.util.zip.ZipFile(tmp.toFile())) {
                    if(archive.size()==0) throw new IllegalArgumentException();
                } catch(java.util.zip.ZipException e) { throw new IllegalArgumentException(); }
                Files.move(tmp,folder.resolve(hash),StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
            } finally { Files.deleteIfExists(tmp); }
            files.add(JSON.toJsonTree(Map.of("path",path,"size",content.length,"sha1",digest("SHA-1",content),"url",FILE_BASE+hash)));
        }
        manifest.addProperty("version",Long.toString(System.currentTimeMillis()));
        saveJson("manifest.json",manifest);
        return manifest;
    }
    synchronized Path published(String hash) throws Exception {
        if(!hash.matches("[a-f0-9]{64}")) return null;
        if(clientFolder!=null)return clientFolder.published(hash);
        var manifest=(JsonElement)data("manifest.json","{\"files\":[]}");
        for(var f:manifest.getAsJsonObject().getAsJsonArray("files"))
            if((FILE_BASE+hash).equals(field(f.getAsJsonObject(),"url"))) return dir.resolve("files").resolve(hash);
        return null;
    }
    Object data(String file,String fallback) throws Exception {
        Path p=dir.resolve(file);
        return JsonParser.parseString(Files.exists(p)?Files.readString(p):fallback);
    }
    void handle(HttpExchange x) throws java.io.IOException {
        try(x) {
            int status=200;
            Object result;
            try {
                String route=x.getRequestMethod()+" "+x.getRequestURI().getPath();
                String h=x.getRequestHeaders().getFirst("Authorization");
                String token=h!=null&&h.startsWith("Bearer ")?h.substring(7):"";
                if(route.startsWith("GET /v1/files/")) {
                    Path file=published(route.substring("GET /v1/files/".length()));
                    if(file==null || !Files.isRegularFile(file)) { x.sendResponseHeaders(404,-1); return; }
                    x.getResponseHeaders().set("Content-Type","application/octet-stream");
                    x.sendResponseHeaders(200,Files.size(file));
                    Files.copy(file,x.getResponseBody());
                    return;
                }
                if(route.contains(" /v1/admin/") || route.equals("PATCH /v1/profile") || route.equals("POST /v1/library") || route.equals("GET /v1/client/manifest")) checkVersion(session(token));
                if(route.contains(" /v1/admin/")) requireAdmin(token);
                int max=switch(route) {
                    case "POST /v1/admin/client-files" -> 45*1024*1024;
                    case "POST /v1/admin/news" -> 128*1024;
                    case "POST /v1/admin/library" -> 131072;
                    default -> 8192;
                };
                byte[] raw=x.getRequestBody().readNBytes(max+1);
                if(raw.length>max) throw new IllegalArgumentException();
                var body=raw.length==0?new JsonObject():JsonParser.parseString(new String(raw,UTF_8)).getAsJsonObject();
                if(route.equals("GET /v1/client/manifest") && "catalog=1".equals(x.getRequestURI().getRawQuery()))body.addProperty("catalog","1");
                if(route.equals("DELETE /v1/admin/client-files")) {
                    String query=x.getRequestURI().getRawQuery();
                    if(query==null || !query.startsWith("path=")) throw new IllegalArgumentException();
                    body.addProperty("path",URLDecoder.decode(query.substring(5),UTF_8));
                }
                if(route.equals("POST /v1/auth/refresh")) checkVersion(refreshSession(body));
                if(route.equals("POST /v1/auth/password") || route.equals("POST /v1/auth/login") || route.equals("POST /v1/auth/register")) {
                    if(limit(x.getRemoteAddress().getAddress().getHostAddress())) {
                        status=429; result=Map.of("message","Повторите через минуту");
                    } else result=route.endsWith("/password") ? changePassword(token,body,x.getRemoteAddress().getAddress()) : auth(route,body,x.getRemoteAddress().getAddress());
                } else if(route.equals("POST /v1/game/ticket")) {
                    result=Map.of("ticket",ticket(token,x.getRemoteAddress().getAddress()));
                } else if(route.equals("POST /v1/admin/player")) {
                    var request=parsePlayer(body);
                    if(request.action.equals("grant") && (!linked(request) ||
                        identity.version(UUID.fromString(request.uuid),request.name)==null))
                        throw new Conflict("Сначала игрок должен войти в AuraLauncher с паролем PAL");
                    try {
                        result=playerAction.apply(token,request);
                        if(request.action.equals("reset")) {
                            String current=identity.version(UUID.fromString(request.uuid),request.name);
                            if(current==null)throw new Conflict("Аккаунт PAL ещё не создан. Выдайте код регистрации.");
                            var response=JSON.toJsonTree(result).getAsJsonObject();
                            response.addProperty("resetCode",recovery(token,request,current));
                            result=response;
                        }
                    }
                    catch(ExecutionException e) {
                        if(e.getCause() instanceof Conflict conflict) throw conflict;
                        if(e.getCause() instanceof SecurityException denied) throw denied;
                        throw e;
                    }
                } else if(route.equals("POST /v1/admin/whitelist") || route.equals("DELETE /v1/admin/whitelist")) {
                    boolean add=route.startsWith("POST");
                    String name=field(body,"name");
                    if(!add) {
                        String q=x.getRequestURI().getRawQuery();
                        if(q==null || !q.startsWith("name=")) throw new IllegalArgumentException();
                        name=URLDecoder.decode(q.substring(5),UTF_8);
                    }
                    try { result=changeWhitelist.apply(token,checkedName(name),add); }
                    catch(ExecutionException e) {
                        if(e.getCause() instanceof Conflict conflict) throw conflict;
                        if(e.getCause() instanceof SecurityException denied) throw denied;
                        throw e;
                    }
                } else if(route.equals("POST /v1/admin/library")) {
                    result=clientFolder.manage(body);
                } else if(route.equals("POST /v1/admin/server-files")) {
                    Path plugins=dir.toAbsolutePath().normalize().getParent();
                    if(!plugins.getFileName().toString().equals("plugins")) throw new IllegalArgumentException();
                    Path root=plugins.getParent();
                    result=ServerFiles.inspect(root,field(body,"path"));
                } else result=api(route,token,body);
            } catch(SecurityException e) {status=401; result=Map.of("message","Проверьте ник, пароль, код и доступ в белом списке");}
            catch(Conflict e) {status=409;result=Map.of("message",e.getMessage());}
            catch(UnsupportedOperationException e) {status=501;result=Map.of("message","Операция недоступна");}
            catch(IllegalArgumentException | JsonParseException e) {status=400;result=Map.of("message",
                x.getRequestURI().getPath().endsWith("/client-files")?"Проверьте имя и формат архива JAR/ZIP до 32 МБ":
                x.getRequestURI().getPath().endsWith("/register")?"Проверьте данные. Для регистрации нужен пароль от 6 символов":"Проверьте поля запроса");}
            catch(ReflectiveOperationException | TimeoutException | ExecutionException e) {
                diagnostic.accept("PAL or service error: "+e.getClass().getSimpleName());
                status=503;result=Map.of("message","Сервис временно недоступен. Повторите позже");
            }
            catch(Exception e) {status=500;result=Map.of("message","Ошибка чтения или записи данных сервера");}
            byte[] out=JSON.toJson(result).getBytes(UTF_8);
            x.getResponseHeaders().set("Content-Type","application/json; charset=utf-8");
            x.getResponseHeaders().set("Cache-Control","no-store");
            x.sendResponseHeaders(status,out.length);
            x.getResponseBody().write(out);
        }
    }
}

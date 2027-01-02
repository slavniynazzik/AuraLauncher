package ru.aura;
import java.nio.file.*;
import java.util.*;
import com.google.gson.*;
public class Smoke {
    static void denied(RunnableCheck action) throws Exception {
        try {action.run(); throw new AssertionError("unexpected success");} catch(SecurityException expected) {}
    }
    interface RunnableCheck {void run() throws Exception;}
    static void request(Api api,javax.net.ssl.SSLContext tls,String token,String route,String body,int status) throws Exception {
        try(var local=new java.net.Socket("127.0.0.1",api.http.getAddress().getPort());
            var socket=(javax.net.ssl.SSLSocket)tls.getSocketFactory().createSocket(local,"1.msk.game.apexnodes.xyz",24388,true)) {
            var params=socket.getSSLParameters();
            params.setEndpointIdentificationAlgorithm("HTTPS");
            socket.setSSLParameters(params);
            socket.setSoTimeout(5000);
            byte[] data=body.getBytes(java.nio.charset.StandardCharsets.UTF_8);
            String header=route+" HTTP/1.1\r\nHost: 1.msk.game.apexnodes.xyz\r\nAuthorization: Bearer "+token+
                "\r\nContent-Type: application/json\r\nContent-Length: "+data.length+"\r\nConnection: close\r\n\r\n";
            socket.getOutputStream().write(header.getBytes());
            socket.getOutputStream().write(data);
            String reply=new String(socket.getInputStream().readAllBytes());
            if(!reply.startsWith("HTTP/1.1 "+status+" ")) throw new AssertionError(route+" "+reply.lines().findFirst());
        }
    }
    public static void main(String[] args) throws Exception {
        var root=Files.createTempDirectory("aura-test");
        var folder=Files.createDirectories(root.resolve("plugins/Example/nested"));
        Files.writeString(folder.resolve("config.yml"),"enabled: true\npassword: hidden-value\napi-key: hidden-value\n");
        Files.createDirectories(root.resolve("plugins/AuraBridge/accounts"));
        Files.writeString(folder.resolve("example.jar"),"test");
        String listing=Api.JSON.toJson(ServerFiles.inspect(root,"plugins"));
        if(!listing.contains("Example") || listing.contains("AuraBridge")) throw new AssertionError();
        String config=Api.JSON.toJson(ServerFiles.inspect(root,"plugins/Example/nested/config.yml"));
        if(config.contains("hidden-value") || !config.contains("enabled")) throw new AssertionError();
        for(String path:List.of("plugins/../server.properties","plugins/AuraBridge/accounts","plugins/PAL",
                "plugins/Example/nested/example.jar","/plugins","plugins/Example\\config.yml","world")) {
            try {ServerFiles.inspect(root,path);throw new AssertionError(path);}
            catch(IllegalArgumentException expected) {}
        }
        System.out.println("PASS server folders, nested config, filtering and restricted paths");
        Files.createDirectory(root.resolve("accounts"));
        var api=new Api(root);
        var testLibrary=new ClientFolder(root.resolve("TestLibrary"));
        testLibrary.scan();
        Path jar=root.resolve("TestLibrary/required/mods/test.jar");
        try(var out=new java.util.zip.ZipOutputStream(Files.newOutputStream(jar))){
            out.putNextEntry(new java.util.zip.ZipEntry("fabric.mod.json"));
            out.write("{}".getBytes());
        }
        testLibrary.scan();
        var original=testLibrary.manifest(true);
        var edit=new JsonObject();
        edit.addProperty("base",Api.field(original,"version"));
        edit.addProperty("op","type");edit.addProperty("path","mods/test.jar");
        edit.addProperty("type","recommended");edit.addProperty("note","Test");
        testLibrary.manage(edit);
        if(Files.exists(jar)||!Api.field(testLibrary.manifest(true).getAsJsonArray("files").get(0).getAsJsonObject(),"type").equals("recommended"))throw new AssertionError();
        try {testLibrary.manage(edit);throw new AssertionError();}catch(Api.Conflict expected){}
        edit.addProperty("op","restore");edit.addProperty("revision",Api.field(original,"version"));
        edit.addProperty("base",Api.field(testLibrary.manifest(true),"version"));
        testLibrary.manage(edit);
        if(!Files.exists(jar)||!original.equals(testLibrary.manifest(true)))throw new AssertionError("restore");
        System.out.println("PASS library history, recommendations, stale edit and rollback");
        var authIp=java.net.InetAddress.getLoopbackAddress();
        var fake=new Api.Identity() {
            String password;
            public String version(UUID id,String n){return password;}
            public String verify(UUID id,String n,String p,java.net.InetAddress address,boolean create){
                if(create && password==null) password=p;
                if(!p.equals(password)) throw new SecurityException();
                return password;
            }
            public void reset(UUID id,String n,String next,String expected,String otp) {
                if(!"123456".equals(otp))throw new SecurityException();
                if(!expected.equals(password))throw new SecurityException();
                password=next;
            }
            public void change(UUID id,String n,String p,String next,java.net.InetAddress address){
                verify(id,n,p,address,false);
                password=next;
            }
        };
        api.identity=fake;
        api.allowed=Map.of("Player123",UUID.randomUUID().toString());
        String code=api.invite("Player123").split(" ")[2];
        var b=new JsonObject();
        b.addProperty("login","Player123"); b.addProperty("password",Api.random());
        denied(()->api.auth("POST /v1/auth/register",b,authIp));
        b.addProperty("invite",code);
        b.addProperty("password","Ab3xY");
        try {api.auth("POST /v1/auth/register",b,authIp);throw new AssertionError();}
        catch(IllegalArgumentException expected) {}
        fake.password="Ab3xY7";
        b.addProperty("password",fake.password);
        var initial=Api.JSON.toJsonTree(api.auth("POST /v1/auth/register",b,authIp)).getAsJsonObject();
        denied(()->api.auth("POST /v1/auth/register",b,authIp));
        if(Files.readString(api.path("Player123")).contains(Api.field(b,"password"))) throw new AssertionError();
        try {
            api.start(0);
            var ks=java.security.KeyStore.getInstance("PKCS12");
            ks.load(null,null);
            ks.setCertificateEntry("aura",java.security.cert.CertificateFactory.getInstance("X.509")
                .generateCertificate(new java.io.ByteArrayInputStream(Files.readAllBytes(root.resolve("apex.der")))));
            var tm=javax.net.ssl.TrustManagerFactory.getInstance(javax.net.ssl.TrustManagerFactory.getDefaultAlgorithm());
            tm.init(ks);
            var tls=javax.net.ssl.SSLContext.getInstance("TLS");
            tls.init(null,tm.getTrustManagers(),null);
            try(var local=new java.net.Socket("127.0.0.1",api.http.getAddress().getPort());
                var socket=(javax.net.ssl.SSLSocket)tls.getSocketFactory().createSocket(local,"1.msk.game.apexnodes.xyz",24388,true)) {
                var params=socket.getSSLParameters();
                params.setEndpointIdentificationAlgorithm("HTTPS");
                socket.setSSLParameters(params);
                socket.setSoTimeout(5000);
                socket.getOutputStream().write("GET /v1/launcher/config HTTP/1.1\r\nHost: 1.msk.game.apexnodes.xyz\r\nConnection: close\r\n\r\n".getBytes());
                if(!new String(socket.getInputStream().readAllBytes()).contains("200 OK")) throw new AssertionError();
            var bearer=Api.field(initial,"accessToken");
            var changes=new ArrayList<String>();
            api.changeWhitelist=(token,name,add)->{ changes.add(name+":"+add);return Map.of("entries",List.of(),"enabled",true); };
            request(api,tls,bearer,"POST /v1/admin/whitelist","{\"name\":\"TestUser\"}",401);
            String endpoint="POST /v1/admin/player";
            String me=api.allowed.get("Player123");
            String other=UUID.randomUUID().toString();
            api.allowed=Map.of("Player123",me,"PlayerTwo",other);
            var actions=new ArrayList<String>();
            api.playerAction=(token,r)->{
                r.checkTarget(r.uuid().equals(me),r.action().equals("unban"),api.linked(r));
                actions.add(r.action()+":"+r.minutes());
                return Map.of("online",false);
            };
            var input=new JsonObject();
            input.addProperty("action","stats");input.addProperty("name","PlayerTwo");input.addProperty("uuid",other);
            request(api,tls,bearer,endpoint,input.toString(),401);
            api.admins=Set.of(me);
            request(api,tls,bearer,endpoint,input.toString(),200);
            input.addProperty("action","ban");
            request(api,tls,bearer,endpoint,input.toString(),400);
            for(int minutes:new int[]{-1,5256001,0,1,60,1440,5256000}) {
                input.addProperty("minutes",minutes);
                boolean valid=minutes>=0 && minutes<=5256000;
                request(api,tls,bearer,endpoint,input.toString(),valid?200:400);
                if(valid) {
                    var end=api.parsePlayer(input).expiration(1000L);
                    if(minutes==0 ? end!=null : end.getTime()!=1000L+minutes*60000L) throw new AssertionError();
                }
            }
            input.addProperty("uuid",me);
            request(api,tls,bearer,endpoint,input.toString(),409);
            input.addProperty("name","Player123");
            request(api,tls,bearer,endpoint,input.toString(),409);
            input.addProperty("name","PlayerTwo");input.addProperty("uuid",other);
            input.addProperty("action","unban");
            request(api,tls,bearer,endpoint,input.toString(),200);
            input.addProperty("action","grant");
            request(api,tls,bearer,endpoint,input.toString(),409);
            input.addProperty("confirmation","PlayerTwo");
            request(api,tls,bearer,endpoint,input.toString(),409);
            api.write(new Api.Account("PlayerTwo",other,null,null,"","classic"));
            request(api,tls,bearer,endpoint,input.toString(),200);
            try { api.parsePlayer(input).checkTarget(false,true,true); throw new AssertionError(); }
            catch(Api.Conflict expected) {}
            if(!actions.equals(List.of("stats:0","ban:0","ban:1","ban:60","ban:1440","ban:5256000","unban:0","grant:0")))
                throw new AssertionError(actions);
            api.allowed=Map.of("Player123",me);
            System.out.println("PASS player menu HTTPS ACL, UUID, ban durations, pardon, protected operators and grant confirmation");
            request(api,tls,bearer,"POST /v1/admin/whitelist","{\"name\":\"TestUser\"}",200);
            request(api,tls,bearer,"DELETE /v1/admin/whitelist?name=TestUser","",200);
            request(api,tls,bearer,"DELETE /v1/admin/whitelist?name=Test%0Astop","",400);
            if(!changes.equals(List.of("TestUser:true","TestUser:false"))) throw new AssertionError();
            System.out.println("PASS HTTPS, whitelist routing and admin authorization");
            }
        } finally { api.stop(); }
        String initialKey=Api.field(initial,"accessToken");
        var firstSession=api.session(initialKey);
        long remaining=firstSession.expires()-System.currentTimeMillis();
        if(remaining>Api.WEEK||remaining<Api.WEEK-300000||firstSession.expires()-firstSession.accessUntil()!=Api.WEEK-Api.HOUR)
            throw new AssertionError("Session duration");
        String rawSession=Files.readString(root.resolve("sessions.json"));
        for(String secret:List.of(initialKey,Api.field(initial,"refreshToken"),fake.password))
            if(rawSession.contains(secret))throw new AssertionError("Secret in session file");
        var reboot=new Api(root);reboot.allowed=api.allowed;reboot.identity=fake;
        if(!firstSession.equals(reboot.session(initialKey)))throw new AssertionError("Session not restored");
        var nearEnd=new Api.Session(firstSession.name(),firstSession.uuid(),firstSession.refresh(),
            System.currentTimeMillis()+90000,System.currentTimeMillis()-1000,firstSession.version());
        reboot.sessions.put(Api.fingerprint(initialKey),nearEnd);
        denied(()->reboot.api("POST /v1/library",initialKey,new JsonObject()));
        var rotated=Api.JSON.toJsonTree(reboot.api("POST /v1/auth/refresh","",initial)).getAsJsonObject();
        var last=Api.field(rotated,"accessToken");
        var restarted=new Api(root);restarted.allowed=api.allowed;restarted.identity=fake;
        var finalSession=restarted.session(last);
        if(finalSession.expires()!=nearEnd.expires()||finalSession.accessUntil()!=nearEnd.expires())throw new AssertionError("Sliding expiration");
        denied(()->restarted.api("POST /v1/auth/refresh","",initial));
        restarted.api("POST /v1/auth/logout",last,new JsonObject());
        if(new Api(root).session(last)!=null)throw new AssertionError("Logout not persisted");
        var expired=new Api.Session(firstSession.name(),firstSession.uuid(),firstSession.refresh(),1,1,firstSession.version());
        restarted.sessions.put(Api.fingerprint(initialKey),expired);
        denied(()->restarted.api("POST /v1/auth/refresh","",initial));
        System.out.println("PASS 7 day deadline, short access, restart, rotation, expiry and logout");
        var later=new Api(root); later.allowed=api.allowed; later.identity=fake;
        var bad=b.deepCopy(); bad.addProperty("password","anotherpass");
        denied(()->later.auth("POST /v1/auth/login",bad,authIp));
        var s=Api.JSON.toJsonTree(later.auth("POST /v1/auth/login",b,authIp)).getAsJsonObject();
        var next=Api.JSON.toJsonTree(later.api("POST /v1/auth/refresh","",s)).getAsJsonObject();
        denied(()->later.api("POST /v1/auth/refresh","",s));
        String access=Api.field(next,"accessToken");
        var pref=new JsonObject();pref.addProperty("favorite","AANobbMI");pref.addProperty("enabled",true);
        denied(()->later.api("POST /v1/library","invalid",pref));
        later.api("POST /v1/library",access,pref);
        if(!Api.JSON.toJson(later.api("POST /v1/library",access,new JsonObject())).contains("AANobbMI"))throw new AssertionError();
        pref.addProperty("enabled",false);
        if(Api.JSON.toJson(later.api("POST /v1/library",access,pref)).contains("AANobbMI"))throw new AssertionError();
        System.out.println("PASS favorite persistence, account ACL and removal");
        var ip=java.net.InetAddress.getLoopbackAddress();
        var uid=later.allowed.get("Player123");
        denied(()->later.ticket("invalid",ip));
        String suffix=".aura.invalid";
        String host=later.ticket(access,ip)+suffix;
        // A direct connection must not claim even an outstanding ticket for this exact user.
        if(later.claim("1.msk.game.apexnodes.xyz","Player123",uid,ip)!=null ||
           later.claim("1.msk.game.apexnodes.xyz","PalOnly",UUID.randomUUID().toString(),ip)!=null ||
           !later.tickets.containsKey(host.substring(0,48))) throw new AssertionError();
        System.out.println("PASS ordinary launchers leave PAL in control, with or without an Aura profile");
        if(later.consume(host,"Other",uid,ip)) throw new AssertionError();
        if(later.consume(later.ticket(access,ip)+suffix,"Player123","wrong",ip)) throw new AssertionError();
        if(later.consume(later.ticket(access,ip)+suffix,"Player123",uid,java.net.InetAddress.getByName("192.0.2.1"))) throw new AssertionError();
        host=later.ticket(access,ip)+suffix;
        if(!later.consume(host,"Player123",uid,ip) || later.consume(host,"Player123",uid,ip)) throw new AssertionError();
        if(later.consume("1.msk.game.apexnodes.xyz","Player123",uid,ip)) throw new AssertionError();
        System.out.println("PASS one-use PAL ticket, wrong IP/name/UUID, ordinary client");
        denied(()->later.api("GET /v1/admin/whitelist",access,b));
        var article=new JsonObject();
        article.addProperty("title","Открытие сезона");
        article.addProperty("body","## Старт\n**Сегодня**");
        article.addProperty("tag","Сезон");
        denied(()->later.api("POST /v1/admin/news",access,article));
        denied(()->later.api("POST /v1/admin/invite",access,b));
        try {Api.checkedName("nick\nstop");throw new AssertionError();}
        catch(IllegalArgumentException expected) {}
        var file=new JsonObject();
        file.addProperty("path","resourcepacks/Test + 1.zip");
        denied(()->later.api("POST /v1/admin/client-files",access,file));
        later.admins=Set.copyOf(later.allowed.values());
        var target=new JsonObject();
        target.addProperty("name","Player123");
        try {later.api("POST /v1/admin/invite",access,target);throw new AssertionError();}
        catch(Api.Conflict expected) {}
        later.allowed=Map.of("Player123",uid,"NewPlayer",UUID.randomUUID().toString());
        target.addProperty("name","NewPlayer");
        later.api("POST /v1/admin/invite",access,target);
        var previous=later.invites.get("NewPlayer");
        later.admins=Set.copyOf(later.allowed.values());
        later.api("POST /v1/admin/invite",access,target);
        if(previous==null || later.invites.get("NewPlayer").code().equals(previous.code())) throw new AssertionError();
        later.admins=Set.of(uid);
        System.out.println("PASS admin invitation for a second operator and code rotation");
        later.api("POST /v1/admin/news",access,article);
        var persisted=new Api(root);
        if(!persisted.api("GET /v1/news","",b).toString().contains("**Сегодня**")) throw new AssertionError();
        String articleId=Api.field(((JsonArray)later.api("GET /v1/news","",b)).get(0).getAsJsonObject(),"id");
        article.addProperty("id",articleId);
        article.addProperty("title","Правка");
        var edited=(JsonArray)later.api("POST /v1/admin/news",access,article);
        if(edited.size()!=1 || !edited.toString().contains("Правка")) throw new AssertionError();
        article.addProperty("action","delete");
        later.api("POST /v1/admin/news",access,article);
        if(((JsonArray)persisted.api("GET /v1/news","",b)).size()!=0) throw new AssertionError();
        System.out.println("PASS invitations, operator protection, edit/delete news");
        persisted.stop();
        var buf=new java.io.ByteArrayOutputStream();
        try(var zip=new java.util.zip.ZipOutputStream(buf)) {
            zip.putNextEntry(new java.util.zip.ZipEntry("pack.mcmeta"));
            zip.write("{}".getBytes());
        }
        file.addProperty("contentBase64",Base64.getEncoder().encodeToString(buf.toByteArray()));
        later.api("POST /v1/admin/client-files",access,file);
        var id=Api.digest("SHA-256",buf.toByteArray());
        if(!Arrays.equals(Files.readAllBytes(later.published(id)),buf.toByteArray())) throw new AssertionError();
        if(!later.api("GET /v1/client/manifest",access,b).toString().contains(id)) throw new AssertionError();
        later.api("DELETE /v1/admin/client-files",access,file);
        if(later.published(id)!=null) throw new AssertionError();
        file.addProperty("path","mods/../test.jar");
        try {later.api("POST /v1/admin/client-files",access,file);throw new AssertionError();}
        catch(IllegalArgumentException expected) {}
        System.out.println("PASS news, file ACL, manifest, archive, removal, traversal rejection");
        later.api("GET /v1/client/manifest",access,b);
        later.api("POST /v1/auth/logout",access,b);
        denied(()->later.api("GET /v1/client/manifest",access,b));
        var creds=b.deepCopy();
        var login=Api.JSON.toJsonTree(later.auth("POST /v1/auth/login",creds,authIp)).getAsJsonObject();
        String key=Api.field(login,"accessToken");
        creds.addProperty("newPassword","Y7x3b");
        try {later.changePassword(key,creds,authIp);throw new AssertionError();}
        catch(Api.Conflict expected) {}
        creds.addProperty("newPassword","Y7x3bA");
        later.changePassword(key,creds,authIp);
        denied(()->later.ticket(key,authIp));
        denied(()->later.auth("POST /v1/auth/login",b,authIp));
        creds.addProperty("password",fake.password);
        var again=Api.JSON.toJsonTree(later.auth("POST /v1/auth/login",creds,authIp)).getAsJsonObject();
        String current=Api.field(again,"accessToken");
        fake.password=Api.random();
        denied(()->later.ticket(current,authIp));
        denied(()->later.auth("POST /v1/auth/login",creds,authIp));
        System.out.println("PASS PAL password changes in both directions, revoked session");
        var legacy=new Api(Files.createTempDirectory("legacy-profile"));
        Files.createDirectories(legacy.dir.resolve("accounts"));
        legacy.allowed=later.allowed;
        legacy.identity=fake;
        String salt=Api.random(), legacyPassword=Api.field(b,"password");
        legacy.write(new Api.Account("Player123",uid,salt,
            Base64.getEncoder().encodeToString(Api.derive(legacyPassword,salt)),"","slim"));
        denied(()->legacy.auth("POST /v1/auth/login",b,authIp));
        creds.addProperty("password",fake.password);
        legacy.auth("POST /v1/auth/login",creds,authIp);
        if(legacy.read("Player123").hash()!=null || !"slim".equals(legacy.read("Player123").skinModel()))
            throw new AssertionError();
        fake.password=null;
        denied(()->legacy.auth("POST /v1/auth/login",b,authIp));
        legacy.stop();
        System.out.println("PASS existing PAL password takes priority, profile preserved, no fallback after linking");
        later.stop();
        var pack=new ClientFolder(root.resolve("AuraClient"));
        pack.init(later);
        Path required=root.resolve("AuraClient/required/mods/Base.jar");
        Files.write(required,buf.toByteArray());
        Files.write(root.resolve("AuraClient/optional/resourcepacks/Ruby.zip"),buf.toByteArray());
        Files.write(root.resolve("AuraClient/shaderpacks/Light.zip"),buf.toByteArray());
        Files.writeString(root.resolve("AuraClient/config/demo.json"),"{}");
        Files.writeString(root.resolve("AuraClient/config/server.pass"),"ignored");
        pack.scan();
        if(pack.manifest(true).getAsJsonArray("files").size()!=4 ||
            pack.manifest(false).getAsJsonArray("files").size()!=1 || pack.published(id)==null)throw new AssertionError();
        Files.write(root.resolve("AuraClient/optional/mods/base.jar"),buf.toByteArray());
        try {pack.scan();throw new AssertionError();}catch(IllegalArgumentException expected){}
        Files.delete(root.resolve("AuraClient/optional/mods/base.jar"));
        Files.delete(required);
        pack.scan();
        if(pack.manifest(false).getAsJsonArray("files").size()!=0)throw new AssertionError();
        pack.change("mods/Upload.jar",buf.toByteArray());
        if(!Files.exists(root.resolve("AuraClient/required/mods/Upload.jar")))throw new AssertionError();
        pack.change("mods/Upload.jar",null);
        System.out.println("PASS AuraClient scan, required/optional, legacy mode, duplicates, admin upload and removal");
        var recoveryApi=new Api(root);
        recoveryApi.identity=fake;
        fake.password="Before1";
        String adminId=UUID.randomUUID().toString();
        recoveryApi.allowed=Map.of("Player123",uid,"AdminTest",adminId);
        recoveryApi.admins=Set.of(adminId,uid);
        recoveryApi.write(new Api.Account("AdminTest",adminId,null,null,"","classic"));
        recoveryApi.sessions.put(Api.fingerprint("testAdmin"),new Api.Session("AdminTest",adminId,"unused",System.currentTimeMillis()+Api.WEEK,System.currentTimeMillis()+Api.HOUR,Api.fingerprint(fake.password)));
        var targetReset=new Api.PlayerRequest("reset","Player123",uid,0);
        targetReset.checkTarget(true,false,true);
        denied(()->recoveryApi.recovery("testAdmin",new Api.PlayerRequest("reset","AdminTest",adminId,0),fake.password));
        try {targetReset.checkTarget(true,true,true);throw new AssertionError();}catch(Api.Conflict expected){}
        denied(()->recoveryApi.recovery("unknown",targetReset,fake.password));
        String firstCode=recoveryApi.recovery("testAdmin",targetReset,fake.password);
        String secondCode=recoveryApi.recovery("testAdmin",targetReset,fake.password);
        var recover=b.deepCopy();
        recover.addProperty("login","Player123");
        recover.addProperty("password","After2");
        recover.addProperty("invite",firstCode);
        denied(()->recoveryApi.auth("POST /v1/auth/register",recover,authIp));
        recover.addProperty("invite",secondCode+".000000");
        denied(()->recoveryApi.auth("POST /v1/auth/register",recover,authIp));
        if(!"Before1".equals(fake.password))throw new AssertionError();
        recover.addProperty("invite",recoveryApi.recovery("testAdmin",targetReset,fake.password)+".123456");
        recoveryApi.auth("POST /v1/auth/register",recover,authIp);
        if(!"After2".equals(fake.password))throw new AssertionError();
        denied(()->recoveryApi.auth("POST /v1/auth/register",recover,authIp));
        System.out.println("PASS recovery permissions, rotation, single use and PAL update");
        System.out.println("PASS registration, replay rejection, persistence, invalid password, refresh, ACL, logout");
    }
}

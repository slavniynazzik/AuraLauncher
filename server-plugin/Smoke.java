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
        api.allowed=Map.of("Player123",UUID.randomUUID().toString());
        String code=api.invite("Player123").split(" ")[2];
        var b=new JsonObject();
        b.addProperty("login","Player123"); b.addProperty("password",Api.random());
        denied(()->api.auth("POST /v1/auth/register",b));
        b.addProperty("invite",code);
        api.auth("POST /v1/auth/register",b);
        denied(()->api.auth("POST /v1/auth/register",b));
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
            var bearer=api.sessions.keySet().iterator().next();
            var changes=new ArrayList<String>();
            api.changeWhitelist=(token,name,add)->{ changes.add(name+":"+add);return Map.of("entries",List.of(),"enabled",true); };
            request(api,tls,bearer,"POST /v1/admin/whitelist","{\"name\":\"TestUser\"}",401);
            api.admins=Set.copyOf(api.allowed.values());
            request(api,tls,bearer,"POST /v1/admin/whitelist","{\"name\":\"TestUser\"}",200);
            request(api,tls,bearer,"DELETE /v1/admin/whitelist?name=TestUser","",200);
            request(api,tls,bearer,"DELETE /v1/admin/whitelist?name=Test%0Astop","",400);
            if(!changes.equals(List.of("TestUser:true","TestUser:false"))) throw new AssertionError();
            System.out.println("PASS HTTPS, whitelist routing and admin authorization");
            }
        } finally { api.stop(); }
        var later=new Api(root); later.allowed=api.allowed;
        var bad=b.deepCopy(); bad.addProperty("password","anotherpass");
        denied(()->later.auth("POST /v1/auth/login",bad));
        var s=Api.JSON.toJsonTree(later.auth("POST /v1/auth/login",b)).getAsJsonObject();
        var next=Api.JSON.toJsonTree(later.api("POST /v1/auth/refresh","",s)).getAsJsonObject();
        denied(()->later.api("POST /v1/auth/refresh","",s));
        String access=Api.field(next,"accessToken");
        var ip=java.net.InetAddress.getLoopbackAddress();
        var uid=later.allowed.get("Player123");
        denied(()->later.ticket("invalid",ip));
        String suffix=".aura.invalid";
        String host=later.ticket(access,ip)+suffix;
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
        if(!later.invites.containsKey("NewPlayer")) throw new AssertionError();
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
        later.stop();
        System.out.println("PASS registration, replay rejection, persistence, invalid password, refresh, ACL, logout");
    }
}

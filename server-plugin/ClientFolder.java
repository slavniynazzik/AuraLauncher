package ru.aura;

import com.google.gson.*;
import java.nio.file.*;
import java.nio.file.attribute.BasicFileAttributes;
import java.security.MessageDigest;
import java.util.*;
import java.util.zip.ZipFile;
import static java.nio.file.LinkOption.NOFOLLOW_LINKS;
import static java.nio.file.StandardCopyOption.*;

final class ClientFolder {
    static final List<String> FOLDERS=List.of("required/mods","required/resourcepacks",
        "required/shaderpacks","optional/mods","optional/resourcepacks","shaderpacks","config");
    private record Entry(long size,long modified,Object key,String hash,JsonObject json) {}
    private record Catalog(JsonObject all,JsonObject legacy,Map<String,Path> links) {}
    private final Path root;
    private volatile Catalog catalog;
    private Map<Path,Entry> cache=Map.of();
    ClientFolder(Path root) { this.root=root; }

    private Path folder(String relative) throws Exception {
        Path p=root;
        if(!Files.exists(p,NOFOLLOW_LINKS)) Files.createDirectory(p);
        if(!Files.isDirectory(p,NOFOLLOW_LINKS)) throw new IllegalArgumentException("Invalid AuraClient");
        for(String part:relative.split("/")){
            p=p.resolve(part);
            if(!Files.exists(p,NOFOLLOW_LINKS)) Files.createDirectory(p);
            if(!Files.isDirectory(p,NOFOLLOW_LINKS)) throw new IllegalArgumentException("Invalid pack directory");
        }
        return p;
    }

    static boolean valid(String path) {
        if(path.length()>190 || !path.matches("(mods|resourcepacks|shaderpacks|config)/[a-zA-Z0-9_+() .-]+"))return false;
        String name=path.substring(path.indexOf('/')+1);
        String lower=name.toLowerCase(Locale.ROOT);
        int dot=name.lastIndexOf('.');
        if(name.startsWith(".") || dot<=0 || name.substring(0,dot).matches(".*[ .]") ||
            lower.matches("(con|prn|aux|nul|com[0-9]|lpt[0-9])\\..*"))return false;
        if(path.startsWith("mods/"))return lower.endsWith(".jar");
        if(path.startsWith("config/"))return name.matches(".*\\.(json|toml|properties)");
        return lower.endsWith(".zip");
    }

    // One-time import of files previously uploaded in the administration panel.
    synchronized void init(Api api) throws Exception {
        for(String f:FOLDERS)folder(f);
        Path marker=root.resolve(".imported");
        if(!Files.exists(marker,NOFOLLOW_LINKS)){
            JsonObject old=((JsonElement)api.data("manifest.json","{\"files\":[]}")).getAsJsonObject();
            for(var e:old.getAsJsonArray("files")){
                var file=e.getAsJsonObject();
                String path=Api.field(file,"path"),url=Api.field(file,"url");
                if(!valid(path)||!(path.startsWith("mods/")||path.startsWith("resourcepacks/"))||
                   !url.startsWith(Api.FILE_BASE)||!url.substring(Api.FILE_BASE.length()).matches("[0-9a-f]{64}"))
                    throw new IllegalArgumentException("Unexpected legacy entry");
                Path target=root.resolve("required").resolve(path);
                if(!Files.exists(target,NOFOLLOW_LINKS))
                    Files.copy(api.dir.resolve("files").resolve(url.substring(Api.FILE_BASE.length())),target);
            }
            Files.createFile(marker);
        }
        scan();
    }

    private Entry inspect(Path p,String path,boolean optional) throws Exception {
        var attrs=Files.readAttributes(p,BasicFileAttributes.class,NOFOLLOW_LINKS);
        long size=attrs.size(),mtime=attrs.lastModifiedTime().toMillis();
        if(!attrs.isRegularFile()||size<=0||size>(path.startsWith("config/")?1024L*1024:128L*1024*1024))
            throw new IllegalArgumentException("Invalid size: "+path);
        var previous=cache.get(p);
        if(previous!=null && previous.size==size && previous.modified==mtime && Objects.equals(previous.key,attrs.fileKey()))
            return previous;
        if(!path.startsWith("config/")){
            try(var zip=new ZipFile(p.toFile())){
                if(zip.size()==0)throw new IllegalArgumentException("Empty archive: "+path);
            }
        }
        var sha=MessageDigest.getInstance("SHA-256");
        var legacy=MessageDigest.getInstance("SHA-1");
        try(var in=Files.newInputStream(p,NOFOLLOW_LINKS)){
            var buf=new byte[65536];
            for(int n;(n=in.read(buf))!=-1;){sha.update(buf,0,n);legacy.update(buf,0,n);}
        }
        var after=Files.readAttributes(p,BasicFileAttributes.class,NOFOLLOW_LINKS);
        if(after.size()!=size || !after.lastModifiedTime().equals(attrs.lastModifiedTime()) ||
            !Objects.equals(after.fileKey(),attrs.fileKey()))throw new java.io.IOException("Upload in progress");
        String hash=HexFormat.of().formatHex(sha.digest());
        var json=Api.JSON.toJsonTree(Map.of("path",path,"optional",optional,"sha1",HexFormat.of().formatHex(legacy.digest()),
            "size",size,"url",Api.FILE_BASE+hash)).getAsJsonObject();
        return new Entry(size,mtime,attrs.fileKey(),hash,json);
    }

    synchronized void scan() throws Exception {
        var meta=settings();
        var entries=new LinkedHashMap<Path,Entry>();
        var paths=new HashSet<String>();
        var links=new HashMap<String,Path>();
        var all=new JsonArray();
        var legacy=new JsonArray();
        for(String f:FOLDERS){
            Path directory=folder(f);
            try(var files=Files.list(directory)){
                for(var file:files.sorted().toList()){
                    String path=f.substring(f.lastIndexOf('/')+1)+"/"+file.getFileName();
                    if(!valid(path)||!Files.isRegularFile(file,NOFOLLOW_LINKS))continue;
                    if(!paths.add(path.toLowerCase(Locale.ROOT)))throw new IllegalArgumentException("Duplicate: "+path);
                    var entry=inspect(file,path,f.startsWith("optional/")||f.equals("shaderpacks"));
                    entries.put(file,entry);
                    links.put(entry.hash,file);
                    var json=entry.json.deepCopy();
                    boolean optional=json.get("optional").getAsBoolean();
                    json.addProperty("type",optional?"optional":"required");
                    if(meta.has(path)){
                        var saved=meta.getAsJsonObject(path);
                        if(hash(saved).equals(entry.hash)){
                            for(String name:List.of("project","versionId","label","note"))if(saved.has(name))json.add(name,saved.get(name));
                            if(optional&&Api.field(saved,"type").equals("recommended"))json.addProperty("type","recommended");
                        }
                    }
                    all.add(json);
                    if(f.startsWith("required/")&&!f.endsWith("shaderpacks"))legacy.add(entry.json);
                }
            }
        }
        if(catalog!=null && cache.equals(entries) && catalog.all.get("files").equals(all) && Files.isRegularFile(root.resolve("manifest.json"),NOFOLLOW_LINKS))return;
        String version=Api.digest("SHA-256",Api.JSON.toJson(all).getBytes(java.nio.charset.StandardCharsets.UTF_8)).substring(0,12);
        var next=new Catalog(Api.JSON.toJsonTree(Map.of("version",version,"files",all)).getAsJsonObject(),
            Api.JSON.toJsonTree(Map.of("version",version,"files",legacy)).getAsJsonObject(),Map.copyOf(links));
        snapshot(next);
        Path tmp=Files.createTempFile(root,"manifest-", ".tmp");
        try {
            Files.writeString(tmp,Api.JSON.toJson(next.all));
            Files.move(tmp,root.resolve("manifest.json"),ATOMIC_MOVE,REPLACE_EXISTING);
        } finally {Files.deleteIfExists(tmp);}
        cache=entries;
        catalog=next;
    }
    JsonObject manifest(boolean full){
        var c=catalog;
        if(c==null)throw new Api.Conflict("Проверяем файлы AuraClient. Повторите позже.");
        return full?c.all:c.legacy;
    }
    Path published(String hash) {
        var c=catalog;
        Path file=c==null?null:c.links.get(hash);
        if(file==null || !Files.isRegularFile(file,NOFOLLOW_LINKS))return null;
        for(Path p=file.getParent();p!=null;p=p.getParent()){
            if(!Files.isDirectory(p,NOFOLLOW_LINKS))return null;
            if(p.equals(root))return file;
        }
        return null;
    }
    private JsonObject settings() throws Exception {
        Path p=folder(".library").resolve("projects.json");
        if(!Files.exists(p,NOFOLLOW_LINKS))return new JsonObject();
        if(!Files.isRegularFile(p,NOFOLLOW_LINKS))throw new IllegalArgumentException();
        return JsonParser.parseString(Files.readString(p)).getAsJsonObject();
    }
    private static void write(Path p,JsonElement value)throws Exception{
        Path tmp=Files.createTempFile(p.getParent(),"metadata-",".tmp");
        try{
            Files.writeString(tmp,Api.JSON.toJson(value));
            Files.move(tmp,p,ATOMIC_MOVE,REPLACE_EXISTING);
        }finally{Files.deleteIfExists(tmp);}
    }
    private static String hash(JsonObject e){
        String url=Api.field(e,"url");
        if(!url.startsWith(Api.FILE_BASE)||!url.substring(Api.FILE_BASE.length()).matches("[0-9a-f]{64}"))throw new IllegalArgumentException();
        return url.substring(Api.FILE_BASE.length());
    }
    private void snapshot(Catalog c)throws Exception{
        Path versions=folder(".library/history"), objects=folder(".library/objects");
        String v=Api.field(c.all,"version");
        if(catalog!=null && catalog.all.equals(c.all))return;
        for(var pair:c.links.entrySet()){
            Path obj=objects.resolve(pair.getKey());
            if(!Files.isRegularFile(obj,NOFOLLOW_LINKS)){
                Path tmp=Files.createTempFile(objects,"object-",".tmp");
                try{
                    Files.copy(pair.getValue(),tmp,REPLACE_EXISTING,NOFOLLOW_LINKS);
                    if(!Files.isRegularFile(tmp,NOFOLLOW_LINKS)||!checksum(tmp,"SHA-256").equals(pair.getKey()))throw new Api.Conflict("Файл изменился во время сканирования");
                    Files.move(tmp,obj,ATOMIC_MOVE);
                } finally {Files.deleteIfExists(tmp);}
            }
        }
        Path record=versions.resolve(v+".json");
        if(!Files.exists(record,NOFOLLOW_LINKS))write(record,c.all);
    }
    private static String checksum(Path p,String algorithm)throws Exception{
        var d=MessageDigest.getInstance(algorithm);
        try(var in=Files.newInputStream(p,NOFOLLOW_LINKS)){
            byte[] buf=new byte[65536];int n;
            while((n=in.read(buf))!=-1)d.update(buf,0,n);
        }
        return HexFormat.of().formatHex(d.digest());
    }
    private static String physical(JsonObject f){
        String p=Api.field(f,"path");
        if(!valid(p))throw new IllegalArgumentException();
        if(p.startsWith("config/"))return p;
        String t=Api.field(f,"type");
        if(p.startsWith("shaderpacks/")&&!t.equals("required"))return p;
        return (t.equals("required")?"required/":"optional/")+p;
    }
    private Path location(JsonObject f)throws Exception{
        String p=physical(f);
        return folder(p.substring(0,p.lastIndexOf('/'))).resolve(p.substring(p.lastIndexOf('/')+1));
    }
    private JsonObject revision(String version)throws Exception{
        if(!version.matches("[a-f0-9]{12}"))throw new IllegalArgumentException();
        Path p=folder(".library/history").resolve(version+".json");
        if(!Files.isRegularFile(p,NOFOLLOW_LINKS))throw new Api.Conflict("Версия не найдена");
        return JsonParser.parseString(Files.readString(p)).getAsJsonObject();
    }
    private List<Object> history()throws Exception{
        List<Object> result=new ArrayList<>();
        try(var files=Files.list(folder(".library/history"))){
            for(Path p:files.filter(x->x.getFileName().toString().matches("[a-f0-9]{12}\\.json")&&Files.isRegularFile(x,NOFOLLOW_LINKS)).toList()){
                result.add(Map.of("version",p.getFileName().toString().substring(0,12),"date",Files.getLastModifiedTime(p).toMillis()));
            }
        }
        return result;
    }
    private static Map<String,JsonObject> index(JsonArray all){
        var m=new LinkedHashMap<String,JsonObject>();
        for(var e:all){
            JsonObject f=e.getAsJsonObject();
            String path=Api.field(f,"path");
            if(!valid(path)||m.putIfAbsent(path.toLowerCase(Locale.ROOT),f)!=null)throw new Api.Conflict("Повтор файла: "+path);
        }
        return m;
    }
    // Only touch files whose published path, category or content changed.
    private void apply(Map<String,JsonObject> old,Map<String,JsonObject> next)throws Exception{
        var objects=folder(".library/objects");
        var meta=new JsonObject();
        var staged=new LinkedHashMap<Path,Path>();
        var removed=new LinkedHashMap<Path,Path>();
        var created=new ArrayList<Path>();
        var before=settings();
        try{
            for(var e:next.entrySet()){
                var f=e.getValue();
                String key=e.getKey();
                if(!key.startsWith("config/"))meta.add(Api.field(f,"path"),f);
                if(f.equals(old.get(key)))continue;
                Path blob=objects.resolve(hash(f));
                if(!Files.isRegularFile(blob,NOFOLLOW_LINKS)||!checksum(blob,"SHA-256").equals(hash(f)))throw new Api.Conflict("Архив повреждён");
                Path dst=location(f),tmp=Files.createTempFile(dst.getParent(),"publish-",".tmp");
                staged.put(dst,tmp);
                Files.copy(blob,tmp,REPLACE_EXISTING);
            }
            for(var e:old.entrySet()){
                var f=e.getValue();
                if(f.equals(next.get(e.getKey())))continue;
                Path p=location(f);
                if(!Files.isRegularFile(p,NOFOLLOW_LINKS)||!checksum(p,"SHA-256").equals(hash(f)))throw new Api.Conflict("Файлы изменились. Обновите список");
                Path tmp=p.resolveSibling(UUID.randomUUID()+".bak");
                Files.move(p,tmp,ATOMIC_MOVE);removed.put(p,tmp);
            }
            for(var e:staged.entrySet()){
                Files.move(e.getValue(),e.getKey());created.add(e.getKey());
            }
            write(folder(".library").resolve("projects.json"),meta);
            scan();
        }catch(Exception ex){
            for(Path p:created)Files.deleteIfExists(p);
            for(var e:removed.entrySet())Files.move(e.getValue(),e.getKey());
            write(folder(".library").resolve("projects.json"),before);
            throw ex;
        }finally{for(Path p:staged.values())Files.deleteIfExists(p);}
        for(Path tmp:removed.values())Files.deleteIfExists(tmp);
    }
    private JsonObject download(JsonObject item)throws Exception{
        String path=Api.field(item,"path"),url=Api.field(item,"url"),project=Api.field(item,"project"),ver=Api.field(item,"version");
        if(!valid(path)||path.startsWith("config/")||!project.matches("[a-zA-Z0-9]+")||!ver.matches("[a-zA-Z0-9]+")||
            !url.startsWith("https://cdn.modrinth.com/data/"+project+"/versions/"+ver+"/"))throw new IllegalArgumentException();
        long size=item.get("size").getAsLong();
        if(size<=0||size>67108864)throw new IllegalArgumentException();
        var objects=folder(".library/objects");
        var tmp=Files.createTempFile(objects,"download-",".tmp");
        try{
            var conn=(javax.net.ssl.HttpsURLConnection)java.net.URI.create(url).toURL().openConnection();
            conn.setInstanceFollowRedirects(false);conn.setConnectTimeout(6000);conn.setReadTimeout(15000);
            conn.setRequestProperty("User-Agent","AuraLauncher/AuraBridge-1.9.0");
            try(var in=conn.getInputStream();var out=Files.newOutputStream(tmp)){
                if(conn.getResponseCode()!=200)throw new Api.Conflict("Ошибка CDN");
                byte[] buf=new byte[65536];int n;
                while((n=in.read(buf))!=-1){if((size-=n)<0)throw new IllegalArgumentException();out.write(buf,0,n);}
            }finally{conn.disconnect();}
            if(size!=0||!checksum(tmp,"SHA-512").equalsIgnoreCase(Api.field(item,"sha512")))throw new Api.Conflict("Ошибка проверки файла");
            var e=inspect(tmp,path,false);
            Files.move(tmp,objects.resolve(e.hash),ATOMIC_MOVE,REPLACE_EXISTING);
            var f=e.json.deepCopy();
            f.addProperty("project",project);f.addProperty("versionId",ver);f.addProperty("label",Api.field(item,"label"));
            return f;
        }finally{Files.deleteIfExists(tmp);}
    }

    Object manage(JsonObject b)throws Exception{
        String op=Api.field(b,"op"),type=Api.field(b,"type"),note=Api.field(b,"note");
        List<JsonObject> plan=new ArrayList<>();
        if(op.equals("publish")){
            var items=b.getAsJsonArray("items");
            if(items.size()<1||items.size()>24)throw new IllegalArgumentException();
            long total=0;
            for(var item:items){
                var i=item.getAsJsonObject();
                if((total+=i.get("size").getAsLong())>201326592)throw new IllegalArgumentException();
                plan.add(download(i));
            }
        }
        synchronized(this){
            scan();
            var current=manifest(true);
            if(op.equals("preview"))return revision(Api.field(b,"revision"));
            if(!op.equals("catalog")){
                if(!Api.field(current,"version").equals(Api.field(b,"base")))throw new Api.Conflict("Манифест изменился. Обновите список");
                var old=index(current.getAsJsonArray("files"));
                var next=index(current.deepCopy().getAsJsonArray("files"));
                if(op.equals("restore"))next=index(revision(Api.field(b,"revision")).getAsJsonArray("files"));
                else {
                    if(!Set.of("required","optional","recommended").contains(type)||note.length()>500)throw new IllegalArgumentException();
                    if(op.equals("type")){
                        var f=next.get(Api.field(b,"path").toLowerCase(Locale.ROOT));
                        if(f==null||Api.field(f,"path").startsWith("config/"))throw new IllegalArgumentException();
                        plan.add(f);
                    }else if(!op.equals("publish"))throw new IllegalArgumentException();
                    for(var f:plan){
                        String key=Api.field(f,"path").toLowerCase(Locale.ROOT),id=Api.field(f,"project");
                        if(op.equals("publish")){
                            next.values().removeIf(x->id.equals(Api.field(x,"project")));
                            if(next.containsKey(key))throw new Api.Conflict("Имя файла уже занято: "+key);
                        }
                        boolean required=type.equals("required")|| (f!=plan.get(0)&&old.values().stream().anyMatch(x->id.equals(Api.field(x,"project"))&&!x.get("optional").getAsBoolean()));
                        f.addProperty("type",required?"required":type);f.addProperty("optional",!required);
                        f.addProperty("note",note);next.put(key,f);
                    }
                }
                apply(old,next);
            }
            return Map.of("catalog",manifest(true),"history",history());
        }
    }

    synchronized Object change(String path,byte[] content) throws Exception {
        if(!valid(path) || !(path.startsWith("mods/")||path.startsWith("resourcepacks/")))throw new IllegalArgumentException();
        String kind=path.substring(0,path.indexOf('/'));
        String name=path.substring(path.indexOf('/')+1);
        Path target=folder("required/"+kind).resolve(name);
        if(content==null) {
            if(!Files.isRegularFile(target,NOFOLLOW_LINKS))throw new Api.Conflict("Файл отсутствует");
            Files.delete(target);
        } else {
            if(content.length>Api.MAX_FILE)throw new IllegalArgumentException();
            for(String category:List.of("optional/","required/")){
                try(var files=Files.list(folder(category+kind))){
                    if(files.anyMatch(p->!p.equals(target)&&p.getFileName().toString().equalsIgnoreCase(name)))
                        throw new Api.Conflict("Файл уже есть в другой категории");
                }
            }
            Path tmp=Files.createTempFile(target.getParent(),"upload-", ".tmp");
            try{
                Files.write(tmp,content);
                try(var zip=new ZipFile(tmp.toFile())){if(zip.size()==0)throw new IllegalArgumentException();}
                catch(java.util.zip.ZipException e){throw new IllegalArgumentException();}
                Files.move(tmp,target,ATOMIC_MOVE,REPLACE_EXISTING);
            }finally{Files.deleteIfExists(tmp);}
        }
        scan();
        return manifest(false);
    }
}

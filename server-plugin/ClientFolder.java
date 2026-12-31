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
        "optional/mods","optional/resourcepacks","shaderpacks","config");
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
                    all.add(entry.json);
                    if(f.startsWith("required/"))legacy.add(entry.json);
                }
            }
        }
        if(catalog!=null && cache.equals(entries) && Files.isRegularFile(root.resolve("manifest.json"),NOFOLLOW_LINKS))return;
        String version=Api.digest("SHA-256",Api.JSON.toJson(all).getBytes(java.nio.charset.StandardCharsets.UTF_8)).substring(0,12);
        var next=new Catalog(Api.JSON.toJsonTree(Map.of("version",version,"files",all)).getAsJsonObject(),
            Api.JSON.toJsonTree(Map.of("version",version,"files",legacy)).getAsJsonObject(),Map.copyOf(links));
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

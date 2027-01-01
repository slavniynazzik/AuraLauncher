package ru.aura;
import com.google.gson.*;
import java.net.URI;
import java.nio.file.*;
import java.util.*;

public class LibraryLive {
    public static void main(String[] args)throws Exception{
        Path root=Files.createTempDirectory("aura-modrinth-");
        try{
            var folder=new ClientFolder(root);
            folder.scan();
            var initial=Api.field(folder.manifest(true),"version");
            var body=new JsonObject();
            body.addProperty("base",initial);
            body.addProperty("op","publish");
            body.addProperty("type","recommended");
            var items=new JsonArray();
            for(String[] pair:new String[][]{{"2xpwnIdv","resourcepacks"},{"fokAwHpM","shaderpacks"},{"uim1dISX","mods"}}){
                var connection=URI.create("https://api.modrinth.com/v2/version/"+pair[0]).toURL().openConnection();
                connection.setRequestProperty("User-Agent","AuraLauncher/1.9.0 (github.com/slavniynazzik/AuraLauncher)");
                connection.setConnectTimeout(15000);connection.setReadTimeout(30000);
                JsonObject v;
                try(var in=connection.getInputStream()){v=JsonParser.parseReader(new java.io.InputStreamReader(in)).getAsJsonObject();}
                var file=v.getAsJsonArray("files").get(0).getAsJsonObject();
                var item=new JsonObject();
                item.add("project",v.get("project_id"));item.add("version",v.get("id"));item.add("label",v.get("version_number"));
                item.addProperty("path",pair[1]+"/"+Api.field(file,"filename"));
                item.add("url",file.get("url"));item.add("size",file.get("size"));item.add("sha512",file.getAsJsonObject("hashes").get("sha512"));
                items.add(item);
            }
            body.add("items",items);
            folder.manage(body);
            var catalog=folder.manifest(true);
            if(catalog.getAsJsonArray("files").size()!=3)throw new AssertionError();
            body.addProperty("op","restore");body.addProperty("base",Api.field(catalog,"version"));
            body.addProperty("revision",initial);folder.manage(body);
            if(folder.manifest(true).getAsJsonArray("files").size()!=0)throw new AssertionError();
            System.out.println("PASS live Modrinth mod, shader, resource pack and rollback");
        }finally{
            try(var paths=Files.walk(root)){
                for(var path:paths.sorted(Comparator.reverseOrder()).toList())Files.deleteIfExists(path);
            }
        }
    }
}

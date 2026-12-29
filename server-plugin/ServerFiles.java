package ru.aura;

import java.io.*;
import java.nio.file.*;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.*;
import static java.nio.file.LinkOption.NOFOLLOW_LINKS;

final class ServerFiles {
    static final int LIMIT=512*1024;
    static final Set<String> ROOT=Set.of("plugins","config","bukkit.yml","spigot.yml","commands.yml","permissions.yml","server.properties");
    static final Set<String> HIDDEN=Set.of("aurabridge","pal","accounts","userdata","playerdata","players","logs","backups","database","databases","storage","cache","sessions","keys","secrets","update","libraries","authme","luckperms");
    record Entry(String name,boolean directory,long size,long modified,boolean readable) {}

    static boolean visible(String name) {
        String key=name.toLowerCase(Locale.ROOT);
        return !key.isBlank() && !key.startsWith(".") && !HIDDEN.contains(key)
            && !key.matches(".*(secret|password|credential|token|private|webhook|api[-_]?key|license|jdbc|mysql|redis|database|storage|session|authdata).*")
            && !key.matches(".*\\.(db.*|sqlite.*|p12|pfx|pass|key|pem|der|jks|crt|env|bak|log|old)")
            && name.chars().noneMatch(c->c=='/' || c=='\\' || c==':' || Character.isISOControl(c));
    }
    static boolean config(String name) {
        return name.toLowerCase(Locale.ROOT).matches(".+\\.(yml|yaml|json|toml|properties|conf|ini)");
    }
    static Object inspect(Path root,String path) throws IOException {
        if(path.length()>1024) throw new IllegalArgumentException();
        Path target=root.toAbsolutePath().normalize();
        if(!path.isEmpty()) {
            String[] parts=path.split("/",-1);
            if(!ROOT.contains(parts[0]) || parts.length>24) throw new IllegalArgumentException();
            for(String part:parts) {
                if(!visible(part)) throw new IllegalArgumentException();
                target=target.resolve(part);
                if(Files.isSymbolicLink(target)) throw new IllegalArgumentException();
            }
        }
        if(Files.isDirectory(target,NOFOLLOW_LINKS)) {
            var entries=new ArrayList<Entry>();
            boolean truncated=false;
            try(var stream=Files.newDirectoryStream(target)) {
                for(Path item:stream) {
                    String name=item.getFileName().toString();
                    if(!visible(name) || (path.isEmpty() && !ROOT.contains(name))) continue;
                    BasicFileAttributes attr;
                    try {attr=Files.readAttributes(item,BasicFileAttributes.class,NOFOLLOW_LINKS);}
                    catch(NoSuchFileException e){continue;}
                    if(!attr.isRegularFile() && !attr.isDirectory()) continue;
                    if(entries.size()>=1000){truncated=true;break;}
                    boolean folder=attr.isDirectory();
                    entries.add(new Entry(name,folder,folder?0:attr.size(),attr.lastModifiedTime().toMillis(),
                        folder || (attr.size()<=LIMIT && config(name))));
                }
            }
            entries.sort(Comparator.comparing(Entry::directory).reversed().thenComparing(Entry::name,String.CASE_INSENSITIVE_ORDER));
            return Map.of("entries",entries,"truncated",truncated);
        }
        if(!config(target.getFileName().toString()) || !Files.isRegularFile(target,NOFOLLOW_LINKS))
            throw new IllegalArgumentException();
        try(var in=Files.newInputStream(target,NOFOLLOW_LINKS)) {
            byte[] raw=in.readNBytes(LIMIT+1);
            if(raw.length>LIMIT) throw new IllegalArgumentException();
            String text=new String(raw,java.nio.charset.StandardCharsets.UTF_8);
            if(text.indexOf(0)>=0 || text.contains("PRIVATE KEY")) throw new IllegalArgumentException();
            StringBuilder output=new StringBuilder();
            int masked=-1;
            for(String line:text.split("\\R",-1)) {
                int indent=line.length()-line.stripLeading().length();
                if(masked>=0 && (indent>masked || line.isBlank())) continue;
                masked=-1;
                if(line.toLowerCase(Locale.ROOT).matches(".*(password|passwd|passphrase|secret|credential|token|webhook|bearer|key|jdbc:|redis:|mysql:|mongodb:|authorization|пароль|ptlc_|https?://[^/ ]+@).*")) {
                    output.append(" ".repeat(indent)).append("# [скрыто]\n");
                    masked=indent;
                } else output.append(line).append('\n');
            }
            return Map.of("text",output.toString());
        }
    }
}

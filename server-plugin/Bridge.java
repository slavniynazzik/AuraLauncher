package ru.aura;

import java.util.*;
import org.bukkit.*;
import org.bukkit.command.*;
import org.bukkit.plugin.java.JavaPlugin;

public final class Bridge extends JavaPlugin {
    private Api api;
    public void onEnable() {
        api=new Api(getDataFolder().toPath());
        try {
            snapshot();
            api.playerAction=(token,request)->{
                var task=Bukkit.getScheduler().callSyncMethod(this,()->playerAction(token,request));
                try {return task.get(8,java.util.concurrent.TimeUnit.SECONDS);}
                finally {task.cancel(false);}
            };
            api.changeWhitelist=(token,name,add)->{
                var task=Bukkit.getScheduler().callSyncMethod(this,()->{
                    snapshot();
                    api.requireAdmin(token);
                    String existing=api.allowed.keySet().stream().filter(n->n.equalsIgnoreCase(name)).findFirst().orElse(null);
                    if(add && existing!=null) throw new Api.Conflict("Ник уже в белом списке");
                    if(!add && existing==null) throw new Api.Conflict("Ник уже удалён");
                    if(Bukkit.getOperators().stream().anyMatch(p->name.equalsIgnoreCase(p.getName()) && (!add || !name.equals(p.getName()))))
                        throw new Api.Conflict("Оператора можно только добавить с точным регистром ника");
                    String target=add?name:existing;
                    Bukkit.dispatchCommand(Bukkit.getConsoleSender(),"minecraft:whitelist "+(add?"add ":"remove ")+target);
                    snapshot();
                    if(api.allowed.containsKey(target)!=add) throw new Api.Conflict("Paper не подтвердил изменение белого списка");
                    if(!add) {
                        api.revoke(target);
                    }
                    return api.whitelist;
                });
                try {return task.get(8,java.util.concurrent.TimeUnit.SECONDS);}
                finally {task.cancel(false);}
            };
            api.diagnostic=getLogger()::info;
            api.identity=new PalIdentity(this);
            api.clientFolder=new ClientFolder(getDataFolder().toPath().toAbsolutePath().normalize().getParent().getParent().resolve("AuraClient"));
            api.start(24388);
            var scanning=new java.util.concurrent.atomic.AtomicBoolean();
            Bukkit.getScheduler().runTaskTimerAsynchronously(this,()->{
                if(!scanning.compareAndSet(false,true))return;
                try { api.clientFolder.init(api); }
                catch(Exception e){ getLogger().warning("AuraClient: "+e.getClass().getSimpleName()+" "+e.getMessage()); }
                finally{scanning.set(false);}
            },1,300);
            if(Bukkit.getPluginManager().isPluginEnabled("PAL")) {
                Bukkit.getPluginManager().registerEvents(new PalLogin(this,api),this);
                Bukkit.getScheduler().runTaskLater(this,()->getLogger().info(
                    PalLogin.palCommand()==null?"PAL command unavailable":"PAL integration ready"),40L);
            }
            Bukkit.getScheduler().runTaskTimer(this,this::snapshot,20,100);
        } catch(Exception e) {
            getLogger().severe("AuraBridge startup failed: "+e.getClass().getSimpleName());
            Bukkit.getPluginManager().disablePlugin(this);
        }
    }
    public void onDisable() { if(api!=null) api.stop(); }
    public boolean onCommand(CommandSender sender,Command cmd,String label,String[] args) {
        if(sender!=Bukkit.getConsoleSender()) return true;
        snapshot();
        sender.sendMessage(args.length==1?api.invite(args[0]):"aurainvite <ник>");
        return true;
    }
    private Object playerAction(String token,Api.PlayerRequest request) throws Exception {
        snapshot();
        api.requireAdmin(token);
        String actor=api.session(token).name();
        OfflinePlayer target=Bukkit.getWhitelistedPlayers().stream()
            .filter(p->request.name().equals(p.getName()) && request.uuid().equals(p.getUniqueId().toString()))
            .findFirst().orElseThrow(()->new Api.Conflict("Обновите белый список"));
        var bans=Bukkit.getBanList(io.papermc.paper.ban.BanListType.PROFILE);
        var profile=target.getPlayerProfile();
        boolean linked=api.linked(request);
        if(request.action().equals("reset") && target.isOnline()) throw new Api.Conflict("Игрок должен выйти из игры");
        request.checkTarget(target.isOp(),bans.isBanned(profile),linked);
        var result=new LinkedHashMap<String,Object>();
        if(target.isOnline() || target.hasPlayedBefore()) {
            result.put("minutes",target.getStatistic(Statistic.PLAY_ONE_MINUTE)/1200);
            result.put("kills",target.getStatistic(Statistic.PLAYER_KILLS));
            result.put("mobs",target.getStatistic(Statistic.MOB_KILLS));
            result.put("deaths",target.getStatistic(Statistic.DEATHS));
        } else for(String stat:List.of("minutes","kills","mobs","deaths")) result.put(stat,0);
        result.put("firstPlayed",target.getFirstPlayed());
        result.put("lastSeen",target.getLastSeen());
        switch(request.action()) {
            case "ban" -> {
                Date until=request.expiration(System.currentTimeMillis());
                bans.addBan(profile,"Блокировка администратора",until,actor);
                if(!bans.isBanned(profile)) throw new Api.Conflict("Paper не подтвердил бан");
                api.revoke(request.name());
                var player=target.getPlayer();
                if(player!=null) player.kickPlayer("Доступ заблокирован "+(until==null?"бессрочно":"на "+request.minutes()+" мин."));
            }
            case "unban" -> {
                bans.pardon(profile);
                if(bans.isBanned(profile)) throw new Api.Conflict("Paper не подтвердил снятие бана");
            }
            case "grant" -> {
                api.revoke(request.name());
                target.setOp(true);
                snapshot();
                if(!target.isOp() || !api.admins.contains(request.uuid()))
                    throw new Api.Conflict("Paper не подтвердил выдачу прав");
            }
        }
        if(!request.action().equals("stats"))
            getLogger().info(actor+" -> "+request.action()+" "+request.name()+" minutes="+request.minutes());
        var ban=bans.getBanEntry(profile);
        result.put("banned",ban!=null);
        result.put("expires",ban==null || ban.getExpiration()==null?0L:ban.getExpiration().getTime());
        result.put("online",target.isOnline());
        result.put("admin",target.isOp());
        result.put("linked",linked);
        return result;
    }

    private static String skin(org.bukkit.entity.Player player) {
        try {
            var url=player.getPlayerProfile().getTextures().getSkin();
            if(url!=null && "textures.minecraft.net".equalsIgnoreCase(url.getHost())
                && url.getPath().matches("/texture/[a-f0-9]{32,64}"))
                return url.getPath().substring(9);
        } catch(RuntimeException | LinkageError ignored) { }
        return "";
    }

    private static boolean publiclyVisible(org.bukkit.entity.Player player) {
        if(!player.isVisibleByDefault() || player.isInvisible() ||
            player.getMetadata("vanished").stream().anyMatch(value->value.asBoolean())) return false;
        for(var viewer:Bukkit.getOnlinePlayers())
            if(viewer!=player && !viewer.canSee(player)) return false;
        return true;
    }

    void snapshot() {
        var allowed=new HashMap<String,String>();
        var entries=new ArrayList<Object>();
        var admins=new HashSet<String>();
        for(var p:Bukkit.getWhitelistedPlayers()) {
            if(p.getName()==null) continue;
            String id=p.getUniqueId().toString();
            allowed.put(p.getName(),id);
            if(p.isOp()) admins.add(id);
            entries.add(Map.of("name",p.getName(),"uuid",id,"addedAt",0));
        }
        api.allowed=Map.copyOf(allowed);
        api.admins=Set.copyOf(admins);
        api.whitelist=Map.of("enabled",Bukkit.hasWhitelist(),"entries",entries);
        var players=new ArrayList<Object>();
        var pings=new ArrayList<Object>();
        for(var p:Bukkit.getOnlinePlayers()) {
            if(!publiclyVisible(p)) continue;
            players.add(Map.of("skin",skin(p),"pingMs",Math.max(0,p.getPing()),"name",p.getName(),"role","Игрок","online",true,"hue",180,
                "hours",p.getStatistic(Statistic.PLAY_ONE_MINUTE)/72000.0));
            pings.add(Map.of("name",p.getName(),"pingMs",p.getPing()));
        }
        api.server=Map.of("name","AuraCraft","tagline","Paper • Выживание","description",Bukkit.getMotd(),
            "host","1.msk.game.apexnodes.xyz","port",Bukkit.getPort(),"version",Bukkit.getMinecraftVersion(),
            "online",players.size(),"maxOnline",Bukkit.getMaxPlayers(),"players",players,
            "tags",List.of("Paper",Bukkit.getMinecraftVersion()));
        var r=Runtime.getRuntime();
        var stats=new HashMap<String,Object>();
        stats.put("source","Paper"); stats.put("connected",true); stats.put("simulated",false);
        stats.put("tps",Bukkit.getTPS()[0]); stats.put("mspt",Bukkit.getAverageTickTime());
        stats.put("uptimeSeconds",java.lang.management.ManagementFactory.getRuntimeMXBean().getUptime()/1000);
        stats.put("online",players.size()); stats.put("maxOnline",Bukkit.getMaxPlayers()); stats.put("players",pings);
        stats.put("memoryUsedMb",(r.totalMemory()-r.freeMemory())/1048576);
        stats.put("memoryMaxMb",r.maxMemory()/1048576); stats.put("javaVersion",System.getProperty("java.version"));
        stats.put("serverVersion",Bukkit.getVersion()); stats.put("updatedAt",System.currentTimeMillis());
        api.stats=stats;
    }
}

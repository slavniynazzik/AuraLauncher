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
            api.changeWhitelist=(token,name,add)->{
                var task=Bukkit.getScheduler().callSyncMethod(this,()->{
                    snapshot();
                    api.requireAdmin(token);
                    String existing=api.allowed.keySet().stream().filter(n->n.equalsIgnoreCase(name)).findFirst().orElse(null);
                    if(add && existing!=null) throw new Api.Conflict("Ник уже в белом списке");
                    if(!add && existing==null) throw new Api.Conflict("Ник уже удалён");
                    if(Bukkit.getOperators().stream().anyMatch(p->name.equalsIgnoreCase(p.getName())))
                        throw new Api.Conflict("Изменения для операторов доступны только через консоль");
                    String target=add?name:existing;
                    Bukkit.dispatchCommand(Bukkit.getConsoleSender(),"minecraft:whitelist "+(add?"add ":"remove ")+target);
                    snapshot();
                    if(api.allowed.containsKey(target)!=add) throw new Api.Conflict("Paper не подтвердил изменение белого списка");
                    if(!add) {
                        api.sessions.values().removeIf(s->s.name().equals(target));
                        api.tickets.values().removeIf(t->t.name().equals(target));
                        synchronized(api){ api.invites.remove(target); }
                    }
                    return api.whitelist;
                });
                try {return task.get(8,java.util.concurrent.TimeUnit.SECONDS);}
                finally {task.cancel(false);}
            };
            api.start(24388);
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
            players.add(Map.of("name",p.getName(),"role","Игрок","online",true,"hue",180,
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

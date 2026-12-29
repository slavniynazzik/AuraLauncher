package ru.aura;

import com.bitaspire.pal.PALApi;
import com.bitaspire.pal.account.PALAccount;
import com.bitaspire.pal.auth.AuthSource;
import org.bukkit.Bukkit;
import org.bukkit.entity.Player;
import org.bukkit.event.*;
import org.bukkit.event.player.*;
import java.util.*;
import java.util.concurrent.CompletionStage;

final class PalLogin implements Listener {
    private final Bridge plugin;
    private final Api api;
    private final Set<UUID> automatic=new HashSet<>();
    PalLogin(Bridge plugin,Api api) { this.plugin=plugin; this.api=api; }

    static org.bukkit.command.Command palCommand() {
        var command=Bukkit.getCommandMap().getCommand("pal");
        var pal=Bukkit.getPluginManager().getPlugin("PAL");
        if(command==null || pal==null || !pal.isEnabled()) return null;
        if(command instanceof org.bukkit.command.PluginIdentifiableCommand c)
            return c.getPlugin()==pal?command:null;
        return command.getClass().getClassLoader()==pal.getClass().getClassLoader()?command:null;
    }

    @EventHandler(priority=EventPriority.MONITOR)
    public void join(PlayerJoinEvent event) {
        Player player=event.getPlayer();
        var host=player.getVirtualHost();
        var peer=player.getAddress();
        UUID id=player.getUniqueId();
        if(host==null || peer==null || !api.consume(host.getHostString(),player.getName(),id.toString(),peer.getAddress())) return;
        Bukkit.getScheduler().runTaskLater(plugin,()->check(player),15L);
    }

    private boolean current(Player p) {
        return p.isOnline() && Bukkit.getPlayer(p.getUniqueId())==p && PALApi.isInitialized()
            && p.getUniqueId().toString().equals(api.allowed.get(p.getName()));
    }

    private void check(Player player) {
        if(!current(player)) return;
        UUID id=player.getUniqueId();
        PALApi pal=PALApi.instance();
        String name=player.getName();
        if(pal.getSessionService().isAuthenticated(id)) return;
        try {
            // PAL 0.1.3 exposes no public 2FA query. Missing or changed API means manual login.
            var getter=pal.getClass().getDeclaredMethod("getTwoFactorService");
            getter.setAccessible(true);
            Object service=getter.invoke(pal);
            var lookup=service.getClass().getDeclaredMethod("isEnabled",UUID.class);
            lookup.setAccessible(true);
            var secondFactor=(CompletionStage<?>)lookup.invoke(service,id);
            pal.getAccountService().findById(id).thenCombine(secondFactor,(result,enabled)->{
                if(!Boolean.FALSE.equals(enabled) || result.isEmpty()) return false;
                PALAccount account=result.get();
                return id.equals(account.getUniqueId()) && name.equals(account.getName())
                    && account.getType()==PALAccount.Type.OFFLINE
                    && account.getStatus()==PALAccount.Status.REGISTERED;
            }).thenAccept(ok->{
                if(ok && plugin.isEnabled()) Bukkit.getScheduler().runTask(plugin,()->{
                    if(!current(player) || pal.getSessionService().isAuthenticated(id)) return;
                    var command=palCommand();
                    if(command==null) return;
                    automatic.add(id);
                    command.execute(Bukkit.getConsoleSender(),"pal",new String[]{"force-login",player.getName()});
                    Bukkit.getScheduler().runTaskLater(plugin,()->{
                        if(current(player) && pal.getSessionService().isAuthenticated(id))
                            plugin.getLogger().info("PAL confirmed AuraLauncher login for "+name);
                    },40L);
                });
            }).exceptionally(error->{plugin.getLogger().warning("PAL check failed; manual login required");return null;});
        } catch(ReflectiveOperationException | RuntimeException e) {
            plugin.getLogger().warning("PAL verification unavailable; manual login required");
        }
    }

    @EventHandler(priority=EventPriority.LOWEST)
    public void quit(PlayerQuitEvent event) {
        UUID id=event.getPlayer().getUniqueId();
        if(!automatic.remove(id) || !PALApi.isInitialized()) return;
        var sessions=PALApi.instance().getSessionService();
        if(sessions.getSession(id).filter(s->s.getSource()==AuthSource.ADMIN).isPresent())
            sessions.invalidate(id);
    }
}

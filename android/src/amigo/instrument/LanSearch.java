package amigo.instrument;

import android.os.Build;
import android.os.SystemClock;
import org.json.JSONArray;
import org.json.JSONObject;
import java.io.IOException;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.*;

/** Broadcast a search only while the connection picker is open. Replies are unicast. */
final class LanSearch implements AutoCloseable {
    interface Listener { void update(String devices, String error); }
    static final int PORT = 45827;
    final String nonce = UUID.randomUUID().toString().replace("-", "");
    private final Listener listener;
    private final Map<String, Studio> found = new TreeMap<>();
    private volatile boolean closed;
    private volatile DatagramSocket socket;

    static final class Studio {
        final String address, name;
        final long lastSeen;
        Studio(String address, String name) {
            this.address = address;
            this.name = name;
            lastSeen = SystemClock.elapsedRealtime();
        }
    }

    LanSearch(Listener listener) { this.listener = listener; }

    synchronized Studio lookup(String address) {
        Studio studio = found.get(address);
        return studio != null && SystemClock.elapsedRealtime()-studio.lastSeen < 6500 ? studio : null;
    }

    private Set<InetAddress> broadcasts() throws IOException {
        Set<InetAddress> targets = new HashSet<>();
        targets.add(InetAddress.getByName("255.255.255.255"));
        Enumeration<NetworkInterface> interfaces = NetworkInterface.getNetworkInterfaces();
        while (interfaces != null && interfaces.hasMoreElements()) {
            NetworkInterface iface = interfaces.nextElement();
            if (!iface.isUp() || iface.isLoopback()) continue;
            for (InterfaceAddress item : iface.getInterfaceAddresses()) {
                if (item.getBroadcast() != null) targets.add(item.getBroadcast());
            }
        }
        return targets;
    }

    private synchronized String snapshot() throws Exception {
        long cutoff = SystemClock.elapsedRealtime()-6500;
        found.values().removeIf(s -> s.lastSeen < cutoff);
        JSONArray list = new JSONArray();
        for (Studio s : found.values()) list.put(new JSONObject().put("address",s.address).put("name",s.name));
        return list.toString();
    }

    private synchronized void receive(DatagramPacket packet) {
        if (!(packet.getAddress() instanceof Inet4Address)) return;
        String line = new String(packet.getData(),0,packet.getLength(),StandardCharsets.UTF_8);
        String[] fields = line.split(" ",4);
        if (fields.length!=4 || !fields[0].equals("AMIGO-STUDIO/3") || !fields[1].equals(nonce)
            || !fields[2].matches("[0-9]{1,5}") || fields[3].isEmpty() || fields[3].matches(".*[\\p{Cntrl}].*")) return;
        int port = Integer.parseInt(fields[2]);
        if (port<1 || port>65535) return;
        String addr = packet.getAddress().getHostAddress()+":"+port;
        if (found.containsKey(addr) || found.size()<64) found.put(addr,new Studio(addr,fields[3]));
    }

    void start() {
        new Thread(() -> {
            try (DatagramSocket udp = new DatagramSocket()) {
                socket=udp;
                udp.setBroadcast(true);
                udp.setSoTimeout(400);
                String model=Build.MODEL.replaceAll("\\p{Cntrl}"," ").trim();
                if (model.isEmpty()) model="Android";
                byte[] query=("AMIGO-DISCOVER/3 "+nonce+" "+model.substring(0,Math.min(48,model.length()))).getBytes(StandardCharsets.UTF_8);
                long next=0;
                String previous=null;
                while (!closed) {
                    if (SystemClock.elapsedRealtime()>=next) {
                        int sent=0;
                        for (InetAddress target : broadcasts()) {
                            try { udp.send(new DatagramPacket(query,query.length,target,PORT)); sent++; }
                            catch (IOException ignored) { /* Another interface may still be usable. */ }
                        }
                        if (sent==0) throw new IOException("No broadcast route");
                        next=SystemClock.elapsedRealtime()+1500;
                    }
                    DatagramPacket packet=new DatagramPacket(new byte[512],512);
                    try {udp.receive(packet);receive(packet);} catch(SocketTimeoutException ignored) {}
                    String devices=snapshot();
                    if (!devices.equals(previous) && !closed) { listener.update(devices,"");previous=devices; }
                }
            } catch(Exception e) {
                if (!closed) listener.update("[]","자동 검색을 사용할 수 없습니다. 수동 연결을 이용하세요.");
            }
        },"amigo-discovery").start();
    }

    public void close() {
        closed=true;
        DatagramSocket udp=socket;
        if (udp!=null) udp.close();
    }
}

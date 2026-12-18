import 'package:flutter/material.dart';
import 'package:flutter_map/flutter_map.dart';
import 'package:latlong2/latlong.dart';
import '../models/api_models.dart';
import '../services/api_service.dart';
import 'sighting_upload_screen.dart';

class HomeMapScreen extends StatefulWidget {
  const HomeMapScreen({super.key});

  @override
  State<HomeMapScreen> createState() => _HomeMapScreenState();
}

class _HomeMapScreenState extends State<HomeMapScreen> {
  // Default center matching our test sightings (Pune)
  LatLng _center = const LatLng(18.5204, 73.8567);
  List<NearbySighting> _sightings = [];
  List<FeedingZone> _zones = [];
  List<LatLng> _activeTrail = [];
  String? _selectedDogId;
  bool _loading = false;

  @override
  void initState() {
    super.initState();
    _refreshMapData();
  }

  Future<void> _refreshMapData() async {
    setState(() => _loading = true);
    try {
      final sightings = await ApiService.instance.getNearbySightings(
        _center.latitude,
        _center.longitude,
        radiusMeters: 25000,
      );
      final zones = await ApiService.instance.getNearbyFeedingZones(
        _center.latitude,
        _center.longitude,
        radiusMeters: 25000,
      );
      if (!mounted) return;
      setState(() {
        _sightings = sightings;
        _zones = zones;
      });
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _loadDogTrail(String dogId) async {
    final trail = await ApiService.instance.getDogTrail(dogId);
    if (!mounted) return;
    setState(() {
      _selectedDogId = dogId;
      _activeTrail = trail;
    });
  }

  void _showSightingSheet(NearbySighting s) {
    _loadDogTrail(s.dogId);
    final user = ApiService.instance.currentUser;

    showModalBottomSheet(
      context: context,
      builder: (ctx) => Padding(
        padding: const EdgeInsets.all(20),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Icon(
                  s.anomalyFlag ? Icons.warning_amber : Icons.pets,
                  color: s.anomalyFlag ? Colors.orange : Colors.teal,
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    s.dogName ?? 'Dog ${s.dogId.substring(0, 8)}',
                    style: Theme.of(context).textTheme.titleLarge,
                  ),
                ),
                if (s.anomalyFlag)
                  const Chip(
                    label: Text('Anomaly Flagged'),
                    backgroundColor: Color(0xFFFFF3E0),
                  ),
              ],
            ),
            const SizedBox(height: 8),
            Text('Coords: ${s.lat.toStringAsFixed(5)}, ${s.lon.toStringAsFixed(5)}'),
            Text('Recorded: ${s.recordedAt.toLocal()}'),
            const SizedBox(height: 16),
            Wrap(
              spacing: 12,
              children: [
                FilledButton.icon(
                  icon: const Icon(Icons.restaurant),
                  label: const Text('Log Feeding'),
                  onPressed: () async {
                    Navigator.pop(ctx);
                    await ApiService.instance.logFeeding(
                      dogId: s.dogId,
                      lat: s.lat,
                      lon: s.lon,
                      foodType: 'Kibble & Water',
                    );
                    if (!mounted) return;
                    ScaffoldMessenger.of(context).showSnackBar(
                      const SnackBar(content: Text('Feeding logged!')),
                    );
                  },
                ),
                if (user != null && user.isTrustedOrAdmin)
                  OutlinedButton.icon(
                    icon: const Icon(Icons.verified),
                    label: const Text('Verify Sighting'),
                    onPressed: () async {
                      Navigator.pop(ctx);
                      await ApiService.instance.verifySighting(s.sightingId, true);
                      _refreshMapData();
                    },
                  ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final user = ApiService.instance.currentUser;

    return Scaffold(
      appBar: AppBar(
        title: Text('CanineVision • ${user?.username ?? ''} (${user?.role ?? ''})'),
        actions: [
          if (_selectedDogId != null)
            TextButton.icon(
              onPressed: () => setState(() {
                _selectedDogId = null;
                _activeTrail = [];
              }),
              icon: const Icon(Icons.clear),
              label: const Text('Clear Trail'),
            ),
          IconButton(
            icon: const Icon(Icons.refresh),
            onPressed: _loading ? null : _refreshMapData,
          ),
        ],
      ),
      body: FlutterMap(
        options: MapOptions(
          initialCenter: _center,
          initialZoom: 14.0,
          onTap: (_, latLng) => setState(() => _center = latLng),
        ),
        children: [
          TileLayer(
            urlTemplate: 'https://tile.openstreetmap.org/{z}/{x}/{y}.png',
            userAgentPackageName: 'com.caninevision.app',
          ),
          if (_activeTrail.length >= 2)
            PolylineLayer(
              polylines: [
                Polyline(
                  points: _activeTrail,
                  strokeWidth: 4.5,
                  color: Colors.teal,
                ),
              ],
            ),
          MarkerLayer(
            markers: [
              // Dog Sightings
              ..._sightings.map(
                (s) => Marker(
                  point: LatLng(s.lat, s.lon),
                  width: 40,
                  height: 40,
                  child: GestureDetector(
                    onTap: () => _showSightingSheet(s),
                    child: Icon(
                      Icons.location_on,
                      size: 38,
                      color: s.anomalyFlag ? Colors.orange : Colors.teal,
                    ),
                  ),
                ),
              ),
              // Official Feeding Zones
              ..._zones.map(
                (z) => Marker(
                  point: LatLng(z.lat, z.lon),
                  width: 36,
                  height: 36,
                  child: Tooltip(
                    message: 'Feeding Zone: ${z.name}',
                    child: const Icon(
                      Icons.rice_bowl,
                      size: 30,
                      color: Colors.deepPurple,
                    ),
                  ),
                ),
              ),
            ],
          ),
        ],
      ),
      floatingActionButton: FloatingActionButton.extended(
        icon: const Icon(Icons.add_a_photo),
        label: const Text('Report Sighting'),
        onPressed: () async {
          final uploaded = await Navigator.of(context).push<bool>(
            MaterialPageRoute(
              builder: (_) => SightingUploadScreen(initialLocation: _center),
            ),
          );
          if (uploaded == true) _refreshMapData();
        },
      ),
    );
  }
}

import 'package:dio/dio.dart';
import 'package:file_selector/file_selector.dart';
import 'package:latlong2/latlong.dart';
import '../models/api_models.dart';

class ApiService {
  static final ApiService instance = ApiService._internal();
  ApiService._internal();

  final Dio _dio = Dio(
    BaseOptions(
      baseUrl: 'http://localhost:3000/api/v1',
      connectTimeout: const Duration(seconds: 10),
      receiveTimeout: const Duration(seconds: 30),
    ),
  );

  String? token;
  UserProfile? currentUser;

  void _setAuthHeader() {
    if (token != null) {
      _dio.options.headers['Authorization'] = 'Bearer $token';
    }
  }

  Future<UserProfile> login(String email, String password) async {
    final res = await _dio.post('/auth/login', data: {
      'email': email,
      'password': password,
    });
    token = res.data['token'];
    currentUser = UserProfile.fromJson(res.data['user']);
    _setAuthHeader();
    return currentUser!;
  }

  Future<UserProfile> register(String email, String username, String password) async {
    final res = await _dio.post('/auth/register', data: {
      'email': email,
      'username': username,
      'password': password,
    });
    token = res.data['token'];
    currentUser = UserProfile.fromJson(res.data['user']);
    _setAuthHeader();
    return currentUser!;
  }

  Future<List<NearbySighting>> getNearbySightings(double lat, double lon,
      {double radiusMeters = 5000}) async {
    final res = await _dio.get('/sightings/nearby', queryParameters: {
      'lat': lat,
      'lon': lon,
      'radius_meters': radiusMeters,
    });
    return (res.data as List)
        .map((item) => NearbySighting.fromJson(item))
        .toList();
  }

  Future<List<LatLng>> getDogTrail(String dogId) async {
    final res = await _dio.get('/sightings/dogs/$dogId/trail');
    final geojson = res.data['geojson_linestring'];
    if (geojson == null || geojson['coordinates'] == null) return [];

    // GeoJSON coordinates are [lon, lat]
    final coords = geojson['coordinates'] as List;
    return coords
        .map((c) => LatLng((c[1] as num).toDouble(), (c[0] as num).toDouble()))
        .toList();
  }

  Future<List<FeedingZone>> getNearbyFeedingZones(double lat, double lon,
      {double radiusMeters = 5000}) async {
    final res = await _dio.get('/feeding/zones/nearby', queryParameters: {
      'lat': lat,
      'lon': lon,
      'radius_meters': radiusMeters,
    });
    return (res.data as List)
        .map((item) => FeedingZone.fromJson(item))
        .toList();
  }

  Future<SightingUploadResult> uploadSighting({
    required XFile imageFile,
    required double lat,
    required double lon,
  }) async {
    final bytes = await imageFile.readAsBytes();
    final formData = FormData.fromMap({
      'image': MultipartFile.fromBytes(bytes, filename: imageFile.name),
      'lat': lat.toString(),
      'lon': lon.toString(),
      'gps_accuracy_meters': '12.0',
    });

    final res = await _dio.post('/sightings', data: formData);
    return SightingUploadResult.fromJson(res.data);
  }

  Future<void> logFeeding({
    String? dogId,
    String? zoneId,
    required double lat,
    required double lon,
    required String foodType,
  }) async {
    await _dio.post('/feeding/logs', data: {
      'dog_id': dogId,
      'zone_id': zoneId,
      'lat': lat,
      'lon': lon,
      'food_type': foodType,
    });
  }

  Future<void> verifySighting(String sightingId, bool isValid) async {
    await _dio.post('/feeding/sightings/$sightingId/verify', data: {
      'is_valid': isValid,
    });
  }
}
